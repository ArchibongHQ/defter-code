# DefterCode Phase 1 — Scope Lock

**Locked:** 3 Dec 2026 ~14:07 WAT, Peter (widget tap: "Yes, lock this as
DefterCode Phase 1").

**Phase 1 core (locked):**
- One binary, nothing to install (static musl, target ≤15 MB stripped)
- Any OpenAI-compatible endpoint (base URL + key + model ID, Responses +
  Chat Completions)
- Full-screen TUI, zero flicker (ratatui cell-buffer diff, single render thread)
- Fast shell, file and web tools (in-process Rust)

**Explicitly NOT Phase 1 (later thin surfaces, Phase 2/3):**
- Gateways (Telegram first, Phase 2)
- Voice (Phase 3)
- Desktop app (Tauri wrapping defter-core, Phase 3)

**Rule:** nothing in Phase 0 or Phase 1 may depend on gateways, voice, or
desktop. Any slice that finds itself needing one of those must stop and flag
it to the coordinator instead of building it.
