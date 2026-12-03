# DefterCode

A lean Rust coding agent owned by Defter Technologies: one static binary,
any OpenAI-compatible endpoint, a full-screen TUI with zero flicker, and
fast shell / file / web tools — plus a self-improving loop (skills it writes
and improves, a capped memory, past sessions it can search).

**Status: Phase 0 skeleton.** The workspace builds, the empty TUI launches
and exits cleanly, and CI runs from the first commit. There is **no LLM
call, no tool execution, and no learning pass** in Phase 0 — those are
Phase 1 / Phase 2. See `DEFTERCODE_PLAN.md` (§5) for the full plan.

## Workspace members

| Member | Role |
|---|---|
| `crates/defter-core` | UI-free library — the only place the loop lives (Phase 0: stubs only) |
| `crates/defter-tui` | Thin binary: full-screen ratatui TUI (Phase 0: empty, one frame) |
| `crates/defter-driver` | Thin binary: Jarvis-driver stdio JSON-RPC executor (Phase 0: stub) |
| `crates/defter-cli` | Thin binary `defter`: `--help` / `--version`, wires the others |

## Build

Prerequisites: Rust **1.100.1** (pinned in `rust-toolchain.toml`),
musl targets `x86_64-unknown-linux-musl` + `aarch64-unknown-linux-musl`
(slice 0.1 installed them). Ensure `~/.cargo/bin` is on `PATH`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

```sh
# GNU (host)
cargo build
cargo build --release

# musl static (pure Rust only in Phase 0 — no musl-gcc on this box;
# self-contained linking is set in .cargo/config.toml)
cargo build --release --target x86_64-unknown-linux-musl

# aarch64 musl: installed but NOT smoke-tested (no aarch64 hardware here).
# Build it only if it compiles cleanly; otherwise record as untested.
cargo build --release --target aarch64-unknown-linux-musl
```

## Run

```sh
cargo run -q -p defter -- --help
cargo run -q -p defter -- --version
cargo run -q -p defter-tui -- --smoke-test   # one frame, no TTY, exit 0
cargo run -q -p defter-tui                   # interactive: q / Esc / Ctrl-C to quit
cargo run -q -p defter-driver -- --protocol-version
```

## CI

Local script until a remote exists (no GitHub Actions run yet):

```sh
./scripts/ci.sh
```

Runs: `cargo fmt --check`, `cargo clippy -- -D warnings`, the clean-room
grep, `cargo audit`, `cargo deny check`, tests (`cargo-nextest` if
installed, else `cargo test`), and the TUI smoke test. See `WORKSPACE.md`
for the pinned CI tool versions and the nextest fallback note.

## Licence

MIT — see `LICENSE`. **Flag for Peter to confirm at Phase 0 exit:** MIT is
the plan's clean-room default; it has not yet been confirmed as the final
choice for the project.
