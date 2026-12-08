# DefterCode

A lean Rust coding agent: one static binary, any OpenAI-compatible
endpoint, a full-screen TUI with zero flicker, and fast shell / file /
web tools — plus a self-improving loop (skills it writes and improves,
a capped memory, past sessions it can search).

Maintained by Peter Archibong ([@ArchibongHQ](https://github.com/ArchibongHQ)).

**Status: Phase 0 complete; Phase 1 slices 1.1–1.7 implemented.** The
workspace builds, the full-screen TUI runs (interactive and
`--smoke-test`), the driver answers `--protocol-version`, and CI runs
from the first commit. The core now has a real LLM provider + agent
loop (slice 1.1: async-openai 0.43.0 + raw-reqwest fallback, three-tier
prompt, token accounting, durable inbox, retry ≤ 4), a 13-tool registry
(slice 1.3), SQLite sessions + capped memory (slice 1.4), the
agent-driver stdio JSON-RPC executor (slice 1.5), skills loading
(slice 1.6), and permission policy + sandbox + snapshots/rollback +
diff review (slice 1.7). **Not yet:** no baseline runs have been made
(`seed/baseline.md`), and no learning pass has run — those are Phase 2.
The driver path itself still has no LLM call inside it (a coding agent does
the reasoning). No Phase 1 exit/acceptance is recorded yet. Plan of
record: `~/workspace/scratch/deftercode-plan-2026-12-03/DEFTERCODE_PLAN.md`
(§5); scope lock: `docs/phase0/SCOPE_LOCK.md` (locked 3 Dec 2026).

## Workspace members

| Member | Role |
|---|---|
| `crates/defter-core` | UI-free library — the only place the loop lives (Phase 1: llm 1.1, tools 1.3, store + memory 1.4, driver 1.5, skills 1.6, safety 1.7) |
| `crates/defter-tui` | Thin binary: full-screen ratatui TUI (Phase 1, slice 1.2: single render thread, virtualised transcript) |
| `crates/defter-driver` | Thin binary: agent-driver stdio JSON-RPC executor (Phase 1, slice 1.5: no LLM inside) |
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

# aarch64 musl: smoke-tested by remote CI on a native arm64 runner
# (.github/workflows/ci.yml, job `aarch64`). Local equivalent (needs
# Zig on PATH plus qemu-aarch64, or aarch64 hardware):
# ./scripts/aarch64-smoke-test.sh
cargo build --release --target aarch64-unknown-linux-musl
```

## Run

```sh
cargo run -q -p defter-cli -- --help
cargo run -q -p defter-cli -- --version
cargo run -q -p defter-tui -- --smoke-test   # one frame, no TTY, exit 0
cargo run -q -p defter-tui                   # interactive: q / Esc / Ctrl-C to quit
cargo run -q -p defter-driver -- --protocol-version
```

## CI

Remote CI runs on every PR (`.github/workflows/ci.yml`): it installs the
same pinned tools and calls `./scripts/ci.sh`, so the local script IS the
gate — local and remote cannot drift apart. Run it locally the same way:

```sh
./scripts/ci.sh
```

Runs: `cargo fmt --check`, `cargo clippy -- -D warnings`, the clean-room
grep, `cargo audit`, `cargo deny check`, tests (`cargo-nextest` if
installed, else `cargo test`), the TUI smoke test, and the release build +
binary-strings scan. See `docs/phase0/WORKSPACE.md` for the pinned CI tool
versions and the nextest fallback note.

The same workflow also runs the aarch64 musl smoke test
(`scripts/aarch64-smoke-test.sh`) on a native arm64 runner
(`ubuntu-24.04-arm`).

## Licence

MIT — see `LICENSE`. **Flag for Peter to confirm at Phase 0 exit:** MIT is
the plan's clean-room default; it has not yet been confirmed as the final
choice for the project.
