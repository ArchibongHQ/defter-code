//! DefterCode full-screen TUI (plan §2.3, slice 1.2).
//!
//! Single render thread, event-driven: input (crossterm events), LLM
//! stream chunks and tool results arrive as [`app::UiMessage`]s on one
//! `tokio::mpsc` channel; the render loop drains the queue and draws at
//! most once per 16 ms tick, on change plus a 100 ms heartbeat for
//! spinners. Never draw from a tool task or an LLM callback.
//!
//! `ratatui::init` / `ratatui::run` enters the alternate screen + raw
//! mode once and installs the panic hook that restores the terminal —
//! use it, do not hand-roll init/restore.
//!
//! `--smoke-test` draws one frame on a `TestBackend` (no TTY) and exits
//! 0. `--demo-events` runs a scripted stub agent loop that emits fake
//! [`events::AgentEvent`]s, so the interactive TUI can be exercised
//! against a real coding task without a provider (slice 1.1 not landed).

pub mod app;
pub mod diff;
pub mod editor;
pub mod events;
pub mod palette;
pub mod sanitize;
pub mod theme;
pub mod transcript;

use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::event::{self, Event, KeyEventKind};
use ratatui::{Terminal, backend::TestBackend};
use tokio::sync::mpsc;

use app::{Action, App, UiMessage};
use events::{AgentEvent, ToolCall, ToolResult, Usage};
use theme::Theme;

/// Title shown on the TUI screen.
pub const TITLE: &str = "DefterCode";

/// Draw one frame on a `TestBackend` (no TTY needed) and return `Ok(())`.
pub fn smoke_test() -> Result<()> {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend)?;
    let mut app = App::new(Theme::DARK);
    terminal.draw(|f| app.draw(f))?;
    let buffer = terminal.backend().buffer().clone();
    let content: String = buffer.content().iter().map(|cell| cell.symbol()).collect();
    assert!(
        content.contains("DefterCode"),
        "frame must contain the title"
    );
    assert!(
        content.trim().chars().any(|c| !c.is_whitespace()),
        "frame must not be blank"
    );
    println!("defter-tui smoke test ok: one frame drawn, terminal restored");
    Ok(())
}

/// Scripted stub agent loop for `--demo-events`: emits the real
/// [`AgentEvent`]s (slice 1.1 types) with scripted content, so the
/// interactive TUI can be exercised without a provider.
/// No LLM call is made anywhere in the TUI.
pub async fn demo_events(tx: mpsc::Sender<UiMessage>, prompt: String) {
    let send = |tx: &mpsc::Sender<UiMessage>, ev: AgentEvent| {
        let tx = tx.clone();
        async move {
            let _ = tx.send(UiMessage::Agent(ev)).await;
        }
    };
    send(
        &tx,
        AgentEvent::TextDelta(format!("Working on: {prompt}\n")),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    send(
        &tx,
        AgentEvent::ToolCallStarted(ToolCall::new(
            "read",
            serde_json::json!({"path": "src/main.rs"}),
        )),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    send(
        &tx,
        AgentEvent::ToolResult(ToolResult::ok(
            "fn main() {\n    println!(\"hello\");\n}".to_string(),
            3,
        )),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    send(
        &tx,
        AgentEvent::TextDelta("Read the entry point. No changes needed.\n".into()),
    )
    .await;
    send(
        &tx,
        AgentEvent::Done(Usage {
            prompt_tokens: 128,
            completion_tokens: 42,
            cached_tokens: 96,
            ..Default::default()
        }),
    )
    .await;
}

/// Run the interactive TUI with default settings (dark theme, no demo).
/// Kept for existing callers (e.g. `defter-cli`); the binary entry point
/// uses [`run_interactive_with`] instead.
pub fn run_interactive() -> Result<()> {
    run_interactive_with(Theme::default(), false)
}

/// Run the interactive TUI until the user quits. `demo` enables the
/// stub loop: every submitted prompt is answered by [`demo_events`].
pub fn run_interactive_with(theme: Theme, demo: bool) -> Result<()> {
    // Current-thread runtime: the render loop must stay on one thread
    // (single render thread, plan §2.3).
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = rt.block_on(async move {
        let mut terminal = ratatui::init();
        let result = run_event_loop(&mut terminal, theme, demo).await;
        ratatui::restore();
        result
    });
    // The input-reader thread is blocked in crossterm's `event::read`
    // forever; dropping the runtime would join it and hang the exit.
    // `shutdown_background` detaches it instead — the process exits
    // and the thread dies with it. The terminal is already restored
    // by the time we get here.
    rt.shutdown_background();
    result
}

async fn run_event_loop<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    theme: Theme,
    demo: bool,
) -> Result<()>
where
    B::Error: std::error::Error + Send + Sync + 'static,
{
    let (tx, mut rx) = mpsc::channel::<UiMessage>(256);
    let mut app = App::new(theme);

    // Input reader: blocking crossterm reads on a dedicated thread,
    // forwarded as messages on the single channel.
    let input_tx = tx.clone();
    tokio::task::spawn_blocking(move || {
        loop {
            match event::read() {
                Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                    if input_tx.blocking_send(UiMessage::Key(key)).is_err() {
                        break;
                    }
                }
                Ok(Event::Resize(_, _)) => {
                    // Resize is picked up on the next draw (frame.area()).
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    });

    // 100 ms heartbeat for spinners (sent from a timer task so the
    // render loop itself only ever receives on the one channel).
    let tick_tx = tx.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(100));
        loop {
            interval.tick().await;
            if tick_tx.send(UiMessage::Tick).await.is_err() {
                break;
            }
        }
    });

    if demo {
        let tx2 = tx.clone();
        tokio::spawn(demo_events(tx2, "demo: read src/main.rs".to_string()));
    }

    let mut last_draw = Instant::now();
    let mut dirty = true;
    loop {
        // Wait for the next message, but wake at least every 100 ms so
        // the heartbeat keeps spinners moving even with no input.
        let msg = tokio::time::timeout(Duration::from_millis(100), rx.recv()).await;
        // Timeout: heartbeat tick arrives via the timer task.
        let mut got: Option<UiMessage> = msg.ok().flatten();
        // Drain everything already queued, so one draw covers a burst.
        let mut actions: Vec<Action> = Vec::new();
        while let Some(m) = got.take().or_else(|| rx.try_recv().ok()) {
            let action = app.apply(m);
            if action != Action::None {
                actions.push(action);
            }
            dirty = true;
        }
        for action in actions {
            match action {
                Action::Quit => return Ok(()),
                Action::Submitted(prompt) if demo => {
                    let tx2 = tx.clone();
                    tokio::spawn(demo_events(tx2, prompt));
                }
                Action::Demo => {
                    let tx2 = tx.clone();
                    tokio::spawn(demo_events(tx2, "demo: read src/main.rs".to_string()));
                }
                _ => {}
            }
        }
        // Draw at most once per 16 ms tick (60 fps cap), on change or
        // on the heartbeat.
        if dirty && last_draw.elapsed() >= Duration::from_millis(16) {
            terminal.draw(|f| app.draw(f))?;
            last_draw = Instant::now();
            dirty = false;
        } else if dirty {
            tokio::time::sleep(Duration::from_millis(16) - last_draw.elapsed()).await;
            terminal.draw(|f| app.draw(f))?;
            last_draw = Instant::now();
            dirty = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    #[test]
    fn test_backend_frame_is_non_empty() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).expect("TestBackend terminal");
        let mut app = App::new(Theme::DARK);
        terminal.draw(|f| app.draw(f)).expect("draw one frame");
        let buffer = terminal.backend().buffer().clone();
        let content: String = buffer.content().iter().map(|cell| cell.symbol()).collect();
        assert!(content.contains("DefterCode"));
        assert_eq!(*buffer.area(), Rect::new(0, 0, 80, 24));
    }

    #[test]
    fn smoke_test_exits_ok_without_tty() {
        smoke_test().expect("smoke test draws one frame and exits 0");
    }
}
