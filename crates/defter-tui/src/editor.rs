//! Multiline prompt editor on a `ropey` buffer (plan §2.2).
//!
//! Hand-rolled: do NOT adopt `tui-textarea` as a permanent dependency.
//! The editor owns a [`ropey::Rope`], a character cursor, and a
//! single-line-or-multiline view. `Enter` submits (Shift+Enter / Ctrl-J
//! inserts a newline); `submit` returns the text and clears the buffer.

use ropey::Rope;

/// Multiline prompt editor backed by a rope.
#[derive(Debug, Default)]
pub struct Editor {
    rope: Rope,
    /// Cursor position in characters (0..=len_chars).
    cursor: usize,
}

impl Editor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.rope.len_chars() == 0
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Cursor as (line, column), both 0-based, for rendering.
    pub fn cursor_line_col(&self) -> (usize, usize) {
        let line = self.rope.char_to_line(self.cursor);
        let col = self.cursor - self.rope.line_to_char(line);
        (line, col)
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn line(&self, index: usize) -> String {
        self.rope.line(index).to_string()
    }

    pub fn insert_char(&mut self, c: char) {
        self.rope.insert_char(self.cursor, c);
        self.cursor += 1;
    }

    pub fn insert_str(&mut self, s: &str) {
        self.rope.insert(self.cursor, s);
        self.cursor += s.chars().count();
    }

    pub fn insert_newline(&mut self) {
        self.insert_char('\n');
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            self.rope.remove(self.cursor - 1..self.cursor);
            self.cursor -= 1;
        }
    }

    pub fn delete(&mut self) {
        if self.cursor < self.rope.len_chars() {
            self.rope.remove(self.cursor..self.cursor + 1);
        }
    }

    pub fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        if self.cursor < self.rope.len_chars() {
            self.cursor += 1;
        }
    }

    pub fn move_up(&mut self) {
        let (line, col) = self.cursor_line_col();
        if line == 0 {
            self.cursor = 0;
            return;
        }
        let prev_start = self.rope.line_to_char(line - 1);
        let prev_len = self.rope.line(line - 1).len_chars();
        // Line length includes the trailing newline; don't land on it.
        let prev_visible = prev_len.saturating_sub(1);
        self.cursor = prev_start + col.min(prev_visible);
    }

    pub fn move_down(&mut self) {
        let (line, col) = self.cursor_line_col();
        if line + 1 >= self.rope.len_lines() {
            self.cursor = self.rope.len_chars();
            return;
        }
        let next_start = self.rope.line_to_char(line + 1);
        let next_len = self.rope.line(line + 1).len_chars();
        let next_visible = if line + 2 >= self.rope.len_lines() {
            next_len
        } else {
            next_len.saturating_sub(1)
        };
        self.cursor = next_start + col.min(next_visible);
    }

    pub fn move_home(&mut self) {
        let (line, _) = self.cursor_line_col();
        self.cursor = self.rope.line_to_char(line);
    }

    pub fn move_end(&mut self) {
        let (line, _) = self.cursor_line_col();
        let line_len = self.rope.line(line).len_chars();
        let end = self.rope.line_to_char(line) + line_len;
        // Don't land past the trailing newline of a non-final line.
        self.cursor = if line + 1 < self.rope.len_lines() {
            end.saturating_sub(1)
        } else {
            end
        };
    }

    /// Submit: take the current text and clear the buffer.
    pub fn submit(&mut self) -> String {
        let text = self.text();
        self.rope = Rope::new();
        self.cursor = 0;
        text
    }

    pub fn clear(&mut self) {
        self.rope = Rope::new();
        self.cursor = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_submit_clears() {
        let mut e = Editor::new();
        e.insert_str("hello");
        e.insert_newline();
        e.insert_str("world");
        assert_eq!(e.line_count(), 2);
        assert_eq!(e.submit(), "hello\nworld");
        assert!(e.is_empty());
        assert_eq!(e.cursor(), 0);
    }

    #[test]
    fn backspace_delete_and_cursor_moves() {
        let mut e = Editor::new();
        e.insert_str("abc");
        e.backspace();
        assert_eq!(e.text(), "ab");
        e.move_left();
        e.delete();
        assert_eq!(e.text(), "a");
        e.move_home();
        assert_eq!(e.cursor(), 0);
        e.move_end();
        assert_eq!(e.cursor(), 1);
    }

    #[test]
    fn up_down_preserves_column() {
        let mut e = Editor::new();
        e.insert_str("abcd\nef\nxyz");
        // Cursor at end (line 2, col 3); up -> line 1 col min(3,2)=2.
        e.move_up();
        assert_eq!(e.cursor_line_col(), (1, 2));
        e.move_up();
        assert_eq!(e.cursor_line_col(), (0, 2));
        e.move_down();
        assert_eq!(e.cursor_line_col(), (1, 2));
    }

    #[test]
    fn unicode_cursor_counts_chars_not_bytes() {
        let mut e = Editor::new();
        e.insert_str("héllo");
        assert_eq!(e.cursor(), 5);
        e.move_left();
        assert_eq!(e.cursor(), 4);
    }
}
