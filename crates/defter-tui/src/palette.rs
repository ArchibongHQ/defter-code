//! Slash-command palette: the `/` commands available in the prompt.
//! Typing `/` in the editor opens the palette; typing filters it;
//! Enter runs the selected command, Esc closes it.

/// One slash command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlashCommand {
    pub name: &'static str,
    pub description: &'static str,
}

/// All slash commands, in display order.
pub const COMMANDS: &[SlashCommand] = &[
    SlashCommand {
        name: "/help",
        description: "Show keyboard shortcuts and commands",
    },
    SlashCommand {
        name: "/clear",
        description: "Clear the transcript",
    },
    SlashCommand {
        name: "/theme",
        description: "Toggle dark / light theme",
    },
    SlashCommand {
        name: "/diff",
        description: "Review the pending write diff",
    },
    SlashCommand {
        name: "/demo",
        description: "Run a demo agent-event stream",
    },
    SlashCommand {
        name: "/quit",
        description: "Quit the TUI",
    },
];

/// Filter commands by a typed prefix (the text after `/`, case-insensitive).
/// An empty prefix returns all commands.
pub fn filter_commands(prefix: &str) -> Vec<SlashCommand> {
    let needle = prefix.to_lowercase();
    COMMANDS
        .iter()
        .copied()
        .filter(|c| c.name[1..].to_lowercase().starts_with(&needle))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_prefix_returns_all() {
        assert_eq!(filter_commands("").len(), COMMANDS.len());
    }

    #[test]
    fn prefix_filters_case_insensitively() {
        let names: Vec<_> = filter_commands("TH").iter().map(|c| c.name).collect();
        assert_eq!(names, vec!["/theme"]);
        assert!(filter_commands("zzz").is_empty());
    }
}
