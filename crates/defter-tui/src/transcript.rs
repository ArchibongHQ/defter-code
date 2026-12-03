//! Virtualised transcript (plan §2.3).
//!
//! The transcript never renders every message: only the visible window
//! (plus a small overscan) is turned into ratatui lines. Logical entries
//! are wrapped to the current width into a cached row list; the cache is
//! rebuilt only when entries are added/edited or the width changes.
//!
//! Scroll anchors: `scroll_top` is an index into the wrapped rows.
//! * Append: if following the tail, scroll to the bottom; otherwise the
//!   anchor (first visible row) is unchanged.
//! * Prepend: the anchor shifts by the number of rows added above it.
//! * Eviction (cap): rows evicted from the front shift the anchor down
//!   by the evicted count, clamped at 0.
//! * Resize: the anchor is the stable identity (entry id + sub-row) of
//!   the first visible row; after re-wrapping, the view is restored to
//!   that same row when it still exists.
//!
//! Follow-the-tail is on only while the view is at the tail; any manual
//! scroll up turns it off, scrolling to the bottom turns it back on.

use crate::sanitize::sanitize;

/// Who produced a transcript entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    Tool,
    System,
}

/// One logical transcript entry (one message / one tool result).
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: u64,
    pub role: Role,
    /// Sanitized text (already passed through [`sanitize`]).
    pub text: String,
    /// True while a streamed assistant reply is still arriving.
    pub streaming: bool,
}

/// One wrapped display row, with a stable identity for scroll anchoring.
#[derive(Debug, Clone)]
pub struct Row {
    pub entry_id: u64,
    /// Index of this row within its entry's wrapped lines.
    pub sub: usize,
    pub role: Role,
    pub text: String,
    pub streaming: bool,
}

/// Maximum logical entries retained; older entries are evicted from the
/// front (with the scroll anchor adjusted, see above).
pub const MAX_ENTRIES: usize = 10_000;

/// Rows rendered above/below the visible window (overscan).
pub const OVERSCAN: usize = 2;

#[derive(Debug, Default)]
pub struct Transcript {
    entries: Vec<Entry>,
    next_id: u64,
    /// Cached wrapped rows for the last width used.
    cached_rows: Vec<Row>,
    cached_width: usize,
    dirty: bool,
    /// Index into `cached_rows` of the first visible row.
    scroll_top: usize,
    /// True when the view is pinned to the tail.
    follow_tail: bool,
}

impl Transcript {
    pub fn new() -> Self {
        Self {
            follow_tail: true,
            ..Self::default()
        }
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn follow_tail(&self) -> bool {
        self.follow_tail
    }

    pub fn scroll_top(&self) -> usize {
        self.scroll_top
    }

    /// Append a new entry. Returns its id.
    pub fn push(&mut self, role: Role, text: &str) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(Entry {
            id,
            role,
            text: sanitize(text),
            streaming: false,
        });
        self.evict_if_needed();
        self.dirty = true;
        id
    }

    /// Append a streaming assistant entry (text arrives via [`Self::append_stream`]).
    pub fn push_streaming(&mut self, role: Role) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(Entry {
            id,
            role,
            text: String::new(),
            streaming: true,
        });
        self.dirty = true;
        id
    }

    /// Append text to a streaming entry (sanitized on the way in).
    pub fn append_stream(&mut self, id: u64, delta: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.text.push_str(&sanitize(delta));
            self.dirty = true;
        }
    }

    /// Mark a streaming entry finished.
    pub fn finish_stream(&mut self, id: u64) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.streaming = false;
            self.dirty = true;
        }
    }

    /// Prepend entries (e.g. loading older history). The scroll anchor
    /// shifts down by the number of rows added above it.
    pub fn prepend(&mut self, items: &[(Role, String)]) {
        if items.is_empty() {
            return;
        }
        let before = self.wrapped_rows(80).len();
        let mut new_entries: Vec<Entry> = items
            .iter()
            .map(|(role, text)| {
                let id = self.next_id;
                self.next_id += 1;
                Entry {
                    id,
                    role: *role,
                    text: sanitize(text),
                    streaming: false,
                }
            })
            .collect();
        // Prepended entries are older, so they keep ascending ids in order.
        new_entries.append(&mut self.entries);
        self.entries = new_entries;
        self.dirty = true;
        let after = self.wrapped_rows(80).len();
        self.scroll_top = self.scroll_top.saturating_add(after.saturating_sub(before));
        self.evict_if_needed();
    }

    fn evict_if_needed(&mut self) {
        if self.entries.len() <= MAX_ENTRIES {
            return;
        }
        let excess = self.entries.len() - MAX_ENTRIES;
        // Count wrapped rows that will disappear so the anchor can shift.
        let width = self.cached_width.max(1);
        let evicted_rows: usize = self.entries[..excess]
            .iter()
            .map(|e| wrap_lines(&e.text, width).len().max(1))
            .sum();
        self.entries.drain(..excess);
        self.scroll_top = self.scroll_top.saturating_sub(evicted_rows);
        self.dirty = true;
    }

    /// Total wrapped rows at `width` (rebuilding the cache if dirty).
    pub fn total_rows(&mut self, width: usize) -> usize {
        self.wrapped_rows(width).len()
    }

    /// The cached wrapped rows at `width`.
    pub fn wrapped_rows(&mut self, width: usize) -> &[Row] {
        let width = width.max(1);
        if self.dirty || self.cached_width != width {
            self.rebuild(width);
        }
        &self.cached_rows
    }

    fn rebuild(&mut self, width: usize) {
        // Preserve the anchor identity across the rebuild (resize).
        let anchor = self
            .cached_rows
            .get(self.scroll_top)
            .map(|r| (r.entry_id, r.sub));
        let mut rows = Vec::new();
        for entry in &self.entries {
            for (sub, line) in wrap_lines(&entry.text, width).into_iter().enumerate() {
                rows.push(Row {
                    entry_id: entry.id,
                    sub,
                    role: entry.role,
                    text: line,
                    streaming: entry.streaming,
                });
            }
        }
        if rows.is_empty() {
            // Keep at least the anchor lookup sane on an empty transcript.
            self.cached_rows = rows;
            self.cached_width = width;
            self.scroll_top = 0;
            self.dirty = false;
            return;
        }
        self.cached_rows = rows;
        self.cached_width = width;
        self.dirty = false;
        if let Some((entry_id, sub)) = anchor {
            if let Some(pos) = self
                .cached_rows
                .iter()
                .position(|r| r.entry_id == entry_id && r.sub == sub)
            {
                self.scroll_top = pos;
                return;
            }
            // Anchor entry was evicted: fall back to the nearest surviving
            // row from the same entry, else clamp to the top.
            if let Some(pos) = self.cached_rows.iter().position(|r| r.entry_id == entry_id) {
                self.scroll_top = pos;
                return;
            }
        }
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let max_top = self.cached_rows.len().saturating_sub(1);
        if self.scroll_top > max_top {
            self.scroll_top = max_top;
        }
    }

    /// Visible rows for a viewport of `height` rows at `width` columns,
    /// including overscan. Callers render only these.
    pub fn visible_rows(&mut self, width: usize, height: usize) -> Vec<Row> {
        if self.follow_tail {
            self.scroll_to_bottom(width, height);
        }
        let top = self.scroll_top;
        let rows = self.wrapped_rows(width);
        let start = top.saturating_sub(OVERSCAN);
        let end = (top + height + OVERSCAN).min(rows.len());
        rows[start..end].to_vec()
    }

    /// Index of the first visible row (after overscan adjustment, the
    /// caller skips `OVERSCAN` rows when rendering from `scroll_top`).
    pub fn view_start(&mut self, width: usize, height: usize) -> usize {
        if self.follow_tail {
            self.scroll_to_bottom(width, height);
        }
        let _ = self.wrapped_rows(width);
        self.scroll_top
    }

    pub fn scroll_to_bottom(&mut self, width: usize, height: usize) {
        let total = self.wrapped_rows(width).len();
        self.scroll_top = total.saturating_sub(height.max(1));
        self.follow_tail = true;
    }

    pub fn scroll_up(&mut self, lines: usize) {
        self.scroll_top = self.scroll_top.saturating_sub(lines);
        self.follow_tail = false;
    }

    pub fn scroll_down(&mut self, lines: usize, width: usize, height: usize) {
        let total = self.wrapped_rows(width).len();
        let max_top = total.saturating_sub(height.max(1));
        self.scroll_top = (self.scroll_top + lines).min(max_top);
        if self.scroll_top >= max_top {
            self.follow_tail = true;
        }
    }

    /// True when the view is at the tail (used by the render loop to
    /// decide whether an append should pull the view down).
    pub fn at_tail(&mut self, width: usize, height: usize) -> bool {
        let total = self.wrapped_rows(width).len();
        self.scroll_top + height.max(1) >= total
    }
}

/// Wrap sanitized text to `width` columns, preserving explicit newlines.
/// Returns at least one line per entry (empty text yields one empty line).
pub fn wrap_lines(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    for logical in text.split('\n') {
        if logical.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in logical.split_inclusive(' ') {
            // `split_inclusive(' ')` keeps the trailing space on each word;
            // a word longer than the width is hard-split.
            let mut rest = word;
            loop {
                let room = width.saturating_sub(current.chars().count());
                if rest.chars().count() <= room {
                    current.push_str(rest);
                    break;
                }
                if room == 0 {
                    out.push(std::mem::take(&mut current));
                    continue;
                }
                // Fill the current line, then break the word.
                let take: String = rest.chars().take(room).collect();
                current.push_str(&take);
                rest = &rest[take.len()..];
                out.push(std::mem::take(&mut current));
            }
        }
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transcript_with_lines(n: usize) -> Transcript {
        let mut t = Transcript::new();
        for i in 0..n {
            t.push(Role::Assistant, &format!("line {i}"));
        }
        t
    }

    #[test]
    fn append_at_tail_follows_tail() {
        let mut t = transcript_with_lines(5);
        t.scroll_to_bottom(80, 3);
        assert!(t.follow_tail());
        t.push(Role::User, "new");
        let rows = t.visible_rows(80, 3);
        assert!(rows.iter().any(|r| r.text.contains("new")));
    }

    #[test]
    fn append_while_scrolled_up_keeps_anchor() {
        let mut t = transcript_with_lines(20);
        t.scroll_to_bottom(80, 5);
        t.scroll_up(10);
        let top = t.scroll_top();
        t.push(Role::User, "arrives while scrolled up");
        assert_eq!(t.scroll_top(), top);
        assert!(!t.follow_tail());
    }

    #[test]
    fn scroll_down_to_bottom_restores_follow_tail() {
        let mut t = transcript_with_lines(20);
        t.scroll_to_bottom(80, 5);
        t.scroll_up(5);
        assert!(!t.follow_tail());
        t.scroll_down(100, 80, 5);
        assert!(t.follow_tail());
    }

    #[test]
    fn resize_preserves_anchor_row() {
        let mut t = transcript_with_lines(30);
        t.scroll_to_bottom(80, 5);
        t.scroll_up(10);
        let top = t.scroll_top();
        let anchor = t.wrapped_rows(80)[top].clone();
        // Narrow the viewport: re-wrapping must keep the same entry visible.
        let rows = t.wrapped_rows(40);
        let pos = rows
            .iter()
            .position(|r| r.entry_id == anchor.entry_id && r.sub == anchor.sub);
        assert!(pos.is_some(), "anchor row must survive a resize");
        assert_eq!(t.scroll_top(), pos.unwrap());
    }

    #[test]
    fn prepend_shifts_anchor_by_added_rows() {
        let mut t = transcript_with_lines(10);
        t.scroll_to_bottom(80, 5);
        t.scroll_up(3);
        let top_before = t.scroll_top();
        t.prepend(&[(Role::System, "older history".to_string())]);
        assert!(t.scroll_top() > top_before);
    }

    #[test]
    fn wrap_splits_long_words_and_keeps_newlines() {
        let lines = wrap_lines("hello world", 5);
        assert_eq!(lines, vec!["hello", " worl", "d"]);
        let lines = wrap_lines("a\n\nb", 10);
        assert_eq!(lines, vec!["a", "", "b"]);
    }

    #[test]
    fn sanitize_runs_on_push() {
        let mut t = Transcript::new();
        t.push(Role::Tool, "\x1b[31mred\x1b[0m output");
        let rows = t.wrapped_rows(80);
        assert_eq!(rows[0].text, "red output");
    }

    #[test]
    fn streaming_append_and_finish() {
        let mut t = Transcript::new();
        let id = t.push_streaming(Role::Assistant);
        t.append_stream(id, "hel");
        t.append_stream(id, "lo \x1b[31m");
        t.finish_stream(id);
        let rows = t.wrapped_rows(80);
        assert_eq!(rows[0].text, "hello ");
        assert!(!rows[0].streaming);
    }
}
