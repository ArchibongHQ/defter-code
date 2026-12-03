//! Strip/escape ANSI, OSC and control sequences before text reaches the
//! terminal buffer (plan §2.3). Provider, user, tool and log text is
//! untrusted: a raw escape could inject terminal commands, flicker the
//! screen, or rewrite earlier output. Everything rendered by the TUI
//! passes through [`sanitize`] first.
//!
//! Rules:
//! * CSI sequences (`ESC [ ... final-byte`) are removed entirely.
//! * OSC sequences (`ESC ] ... BEL` or `ESC ] ... ESC \`) are removed.
//! * Other ESC sequences (two-char, e.g. `ESC ( B`) are removed.
//! * C0 control characters other than `\n` and `\t` are removed
//!   (`\r` included — a bare carriage return would overwrite the line).
//! * `\t` is expanded to spaces (4-column stops) so wrapping is stable.
//! * DEL (0x7f) is removed. All other Unicode is passed through unchanged.

/// Sanitize untrusted text for display in the TUI buffer.
pub fn sanitize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut col = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                // Escape sequence: consume it, emit nothing.
                match chars.peek() {
                    Some('[') => {
                        chars.next();
                        // CSI: parameter/intermediate bytes 0x20-0x3f,
                        // then a final byte 0x40-0x7e.
                        for c2 in chars.by_ref() {
                            if ('\x40'..='\x7e').contains(&c2) {
                                break;
                            }
                        }
                    }
                    Some(']') => {
                        chars.next();
                        // OSC: ends at BEL or ESC \.
                        for c2 in chars.by_ref() {
                            if c2 == '\x07' {
                                break;
                            }
                            if c2 == '\x1b' {
                                // Consume the trailing backslash if present.
                                if chars.peek() == Some(&'\\') {
                                    chars.next();
                                }
                                break;
                            }
                        }
                    }
                    Some(_) => {
                        // Any other ESC sequence: drop ESC, any
                        // intermediate bytes (0x20-0x2f), and the final
                        // byte (0x30-0x7e), e.g. `ESC ( B`.
                        for c2 in chars.by_ref() {
                            if ('\x30'..='\x7e').contains(&c2) {
                                break;
                            }
                        }
                    }
                    None => {}
                }
            }
            '\n' => {
                out.push('\n');
                col = 0;
            }
            '\t' => {
                let spaces = 4 - (col % 4);
                for _ in 0..spaces {
                    out.push(' ');
                }
                col += spaces;
            }
            c if (c as u32) < 0x20 || c == '\x7f' => {
                // Other C0 controls and DEL: drop.
            }
            c => {
                out.push(c);
                col += 1;
            }
        }
    }
    out
}

/// True if the text contains no escape or control character that
/// [`sanitize`] would remove (other than `\n` / `\t`).
pub fn is_clean(input: &str) -> bool {
    sanitize(input) == input
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_csi_colour_and_cursor_sequences() {
        assert_eq!(sanitize("\x1b[31mred\x1b[0m"), "red");
        assert_eq!(sanitize("a\x1b[2Kb"), "ab");
        assert_eq!(sanitize("\x1b[1;32mgreen\x1b[m"), "green");
    }

    #[test]
    fn strips_osc_hyperlink_and_title_sequences() {
        assert_eq!(
            sanitize("\x1b]8;;https://example.com\x07link\x1b]8;;\x07"),
            "link"
        );
        assert_eq!(sanitize("\x1b]0;title\x1b\\body"), "body");
    }

    #[test]
    fn strips_other_escapes_and_controls() {
        assert_eq!(sanitize("\x1b(Bplain"), "plain");
        assert_eq!(sanitize("a\rb\x00c\x7fd"), "abcd");
        assert_eq!(sanitize("a\nb"), "a\nb");
    }

    #[test]
    fn expands_tabs_to_four_column_stops() {
        assert_eq!(sanitize("\ta"), "    a");
        assert_eq!(sanitize("ab\tc"), "ab  c");
    }

    #[test]
    fn clean_text_passes_through_unchanged() {
        let text = "hello, world — ünïcode ✓\nsecond line";
        assert_eq!(sanitize(text), text);
        assert!(is_clean(text));
        assert!(!is_clean("\x1b[31mred"));
    }
}
