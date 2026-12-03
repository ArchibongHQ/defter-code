//! `defter-core` — the UI-free library at the heart of DefterCode.
//!
//! Phase 0: module stubs only. No feature code lives here yet; each module
//! is a placeholder with a `TODO` marker for the Phase 1 slice that owns it
//! (see `DEFTERCODE_PLAN.md` §5). The library must stay UI-free: no
//! ratatui/crossterm dependency is allowed in this crate.

pub mod driver;
pub mod llm;
pub mod memory;
pub mod skills;
pub mod store;
pub mod tools;

/// Current DefterCode version (mirrors the workspace package version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One-line description of the core, used by the thin binaries.
pub fn describe() -> String {
    format!("defter-core {VERSION} (Phase 0 skeleton — no features yet)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_phase_zero() {
        assert_eq!(VERSION, "0.1.0");
        assert!(describe().contains("Phase 0"));
    }

    #[test]
    fn modules_are_present_as_stubs() {
        // Each stub module exposes a `status()` string so the skeleton is
        // wired end-to-end without any feature code.
        assert!(llm::status().contains("TODO"));
        assert!(tools::status().contains("TODO"));
        assert!(store::status().contains("TODO"));
        assert!(skills::status().contains("TODO"));
        assert!(memory::status().contains("TODO"));
        assert!(driver::status().contains("TODO"));
    }
}
