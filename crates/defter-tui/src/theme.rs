//! Themes (dark / light). Colours are the only place the TUI picks
//! palette values; widgets read them from [`Theme`], never hard-code.

use ratatui::style::Color;

/// A complete TUI colour theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub background: Color,
    pub foreground: Color,
    pub muted: Color,
    pub border: Color,
    pub accent: Color,
    pub user: Color,
    pub assistant: Color,
    pub tool: Color,
    pub error: Color,
    pub diff_add: Color,
    pub diff_del: Color,
    pub selection: Color,
}

impl Theme {
    pub const DARK: Theme = Theme {
        name: "dark",
        background: Color::Black,
        foreground: Color::White,
        muted: Color::Gray,
        border: Color::DarkGray,
        accent: Color::Cyan,
        user: Color::Green,
        assistant: Color::White,
        tool: Color::Yellow,
        error: Color::Red,
        diff_add: Color::Green,
        diff_del: Color::Red,
        selection: Color::Blue,
    };

    pub const LIGHT: Theme = Theme {
        name: "light",
        background: Color::White,
        foreground: Color::Black,
        muted: Color::DarkGray,
        border: Color::Gray,
        accent: Color::Blue,
        user: Color::Green,
        assistant: Color::Black,
        tool: Color::Yellow,
        error: Color::Red,
        diff_add: Color::Green,
        diff_del: Color::Red,
        selection: Color::LightBlue,
    };

    pub fn toggle(self) -> Theme {
        if self == Self::DARK {
            Self::LIGHT
        } else {
            Self::DARK
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::DARK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_round_trips() {
        assert_eq!(Theme::DARK.toggle(), Theme::LIGHT);
        assert_eq!(Theme::LIGHT.toggle(), Theme::DARK);
        assert_eq!(Theme::default().name, "dark");
    }
}
