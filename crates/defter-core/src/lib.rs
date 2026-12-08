//! `defter-core` — the UI-free library at the heart of DefterCode.
//!
//! Phase 0 complete; Phase 1 slices 1.1–1.7 implemented (provider +
//! agent loop, prompt architecture, TUI, tools, store + memory, driver,
//! skills, safety). Phase 2 DF-2.02 adds the frozen deterministic
//! evaluator (`eval`); DF-2.01 adds the background learning pass
//! (`learning`). The library must stay UI-free: no
//! ratatui/crossterm dependency is allowed in this crate.

pub mod driver;
pub mod eval;
pub mod evolution;
pub mod learning;
pub mod llm;
pub mod memory;
pub mod safety;
pub mod skills;
pub mod store;
pub mod tools;

/// Current DefterCode version (mirrors the workspace package version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One-line description of the core, used by the thin binaries.
pub fn describe() -> String {
    format!("defter-core {VERSION} (Phase 0 complete; Phase 1 slices 1.1-1.7 implemented)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_phase_one() {
        assert_eq!(VERSION, "0.1.0");
        assert!(describe().contains("Phase 1"));
    }

    #[test]
    fn modules_are_present_as_stubs() {
        // Each stub module exposes a `status()` string so the skeleton is
        // wired end-to-end without any feature code.
        // Slice 1.1: llm is implemented (Phase 1); the assertion is
        // updated here following the slice 1.4 precedent for its own
        // modules (coordinator-owned file, one-line change).
        assert!(llm::status().contains("Phase 1.1"));
        // Slice 1.3: tools is implemented (Phase 1); the remaining modules
        // are still Phase 0 stubs. (Coordinator: same one-line pattern as
        // slice 1.4's store/memory update above.)
        assert!(tools::status().contains("Phase 1.3"));
        // Slice 1.4: store + memory are implemented (Phase 1), so their
        // status strings no longer carry the Phase 0 TODO marker.
        // (Coordinator-owned file: this is the only change slice 1.4
        // makes here — the stale Phase 0 assertion for its own modules.
        // Other slices will hit the same assertion for theirs.)
        assert!(store::status().contains("Phase 1.4"));
        assert!(skills::status().contains("TODO"));
        assert!(memory::status().contains("Phase 1.4"));
        // Slice 1.5: driver is implemented (Phase 1), so its status
        // string no longer carries the Phase 0 TODO marker.
        // (Coordinator-owned file: this is the only change slice 1.5
        // makes here — the stale Phase 0 assertion for its own module.)
        assert!(driver::status().contains("Phase 1.5"));
        // DF-2.01: learning is implemented (Phase 2).
        assert!(learning::status().contains("DF-2.01"));
        // DF-2.03: the deterministic curator is implemented (Phase 2).
        assert!(skills::curator::status().contains("DF-2.03"));
        // DF-2.04: minimal evolution is implemented (Phase 2).
        assert!(evolution::status().contains("DF-2.04"));
    }
}
