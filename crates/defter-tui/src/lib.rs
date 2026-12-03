//! Empty TUI for DefterCode Phase 0.
//!
//! Full-screen, single render thread (plan §2.3): alternate screen + raw
//! mode entered once via `ratatui::init` / `ratatui::run`, which installs the
//! panic hook and restores the terminal. One frame is drawn: a title and a
//! "no features yet" line. Exits cleanly on `q`, `Esc`, or `Ctrl-C`.
//!
//! `--smoke-test` runs the same single frame against ratatui's `TestBackend`
//! instead of the real terminal, so CI can exercise it with no TTY.

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    Terminal,
    backend::TestBackend,
    buffer::Buffer,
    widgets::{Block, Borders, Paragraph},
};

/// Title shown on the Phase 0 empty screen.
pub const TITLE: &str = "DefterCode — Phase 0";

/// Draw the single Phase 0 frame into `frame`'s area.
pub fn draw(frame: &mut ratatui::Frame) {
    let area = frame.area();
    let text = format!(
        "{TITLE}\n\nNo features yet — this is the empty Phase 0 TUI.\n\nPress q, Esc, or Ctrl-C to quit."
    );
    let paragraph = Paragraph::new(text).block(Block::default().borders(Borders::ALL).title(TITLE));
    frame.render_widget(paragraph, area);
}

/// Non-interactive smoke test: draw one frame on a `TestBackend` (no TTY
/// needed), assert the frame is non-empty, and return `Ok(())`.
pub fn smoke_test() -> Result<()> {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend)?;
    terminal.draw(draw)?;
    let buffer = terminal.backend().buffer().clone();
    assert_frame_non_empty(&buffer);
    println!("defter-tui smoke test ok: one frame drawn, terminal restored");
    Ok(())
}

/// Shared assertion for the frame test: the buffer must contain the title.
fn assert_frame_non_empty(buffer: &Buffer) {
    let content: String = buffer.content().iter().map(|cell| cell.symbol()).collect();
    assert!(
        content.contains("DefterCode"),
        "frame must contain the DefterCode title"
    );
    assert!(
        content.trim().chars().any(|c| !c.is_whitespace()),
        "frame must not be blank"
    );
}

/// Run the interactive empty TUI until the user quits.
pub fn run_interactive() -> Result<()> {
    let mut terminal = ratatui::init();
    let result = run_event_loop(&mut terminal);
    ratatui::restore();
    result
}

fn run_event_loop<B: ratatui::backend::Backend>(terminal: &mut Terminal<B>) -> Result<()>
where
    B::Error: std::error::Error + Send + Sync + 'static,
{
    loop {
        terminal.draw(draw)?;
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('q') => break,
                KeyCode::Esc => break,
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                _ => {}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    #[test]
    fn test_backend_frame_is_non_empty() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).expect("TestBackend terminal");
        terminal.draw(draw).expect("draw one frame");
        let buffer = terminal.backend().buffer().clone();
        assert_frame_non_empty(&buffer);
        // The drawn area must actually be the full 80x24 frame.
        assert_eq!(*buffer.area(), Rect::new(0, 0, 80, 24));
    }

    #[test]
    fn smoke_test_exits_ok_without_tty() {
        smoke_test().expect("smoke test draws one frame and exits 0");
    }
}
