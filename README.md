# DefterCode

**DefterCode is desktop software to help developers who want a coding agent they control run one against any model endpoint they choose with a single static binary, a full-screen terminal interface and a permission gate on every tool call.**

**Status:** active development · version 0.1.0 · Linux (x86_64 musl; aarch64 musl smoke-tested in CI) · MIT

[![CI](https://github.com/ArchibongHQ/defter-code/actions/workflows/ci.yml/badge.svg)](https://github.com/ArchibongHQ/defter-code/actions/workflows/ci.yml)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

**Try it from source** (Rust 1.100.1, pinned in `rust-toolchain.toml`):

```sh
git clone https://github.com/ArchibongHQ/defter-code.git
cd defter-code
cargo run -q -p defter-cli -- --help
cargo run -q -p defter-tui -- --smoke-test
```

A model endpoint is needed for a live agent session; the help and smoke-test paths above need no key and no account. Anything the agent wants to run or change passes a permission policy first — see [Configuration, Privacy and Safety](#configuration-privacy-and-safety).

## Contents

- [What It Does](#what-it-does)
- [Why I Built It](#why-i-built-it)
- [Workflow](#workflow)
- [Architecture](#architecture)
- [Quick Start](#quick-start)
- [Standard Procedure](#standard-procedure)
- [Configuration, Privacy and Safety](#configuration-privacy-and-safety)
- [Repository Map](#repository-map)
- [Development](#development)
- [Status and Roadmap](#status-and-roadmap)
- [Contributing](#contributing)
- [Licence](#licence)

## What It Does

- **One binary, your endpoint.** A coding agent that talks to any OpenAI-compatible API instead of locking you to one vendor's service.
- **Full-screen terminal UI.** A ratatui interface with a virtualised transcript, built to redraw without flicker.
- **A real tool loop.** Thirteen tools for shell, file and web work, driven by the model and checked by policy before they act.
- **Memory that stays local.** Sessions and a capped memory live in SQLite on your machine, and past sessions are searchable.
- **Skills.** Reusable instruction packs the agent loads, so behaviour is data you can read and edit, not code you must recompile.
- **Safety rails.** Permission policy, sandboxing, snapshots with rollback, and diff review before changes land.
- **A driver mode for other agents.** A stdio JSON-RPC executor with no model call inside it, so an external coding agent can drive the tools directly.

What it deliberately does not do: it is not a hosted service, it does not phone home, and the driver path never calls a model on its own — reasoning stays with whoever is driving.

Who it is for: developers and agent builders who want a small, inspectable coding agent they can point at their own endpoint. Who should use something else: anyone who wants a polished, hosted, zero-setup product today — this is version 0.1.0 and still moving.

## Why I Built It

**Problem.** Coding agents tend to be either heavy hosted products tied to one model vendor, or thin wrappers with no safety story. I wanted the opposite shape: a lean local binary, bring-your-own endpoint, and permission gates I could read in the source.

**Decisions.**

- **Rust, one static binary.** Musl targets (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`) so the artefact runs without a runtime to install. The cost is slower iteration than a scripting language; the gain is a single file to ship and audit.
- **UI-free core, thin shells.** All of the loop lives in `defter-core`; the TUI, driver and CLI are thin binaries over it. The rejected alternative — logic in the UI — is how agent tools become untestable.
- **Driver with no model inside.** The JSON-RPC executor only runs tools. That keeps one reasoning owner per session and makes the tool surface testable without a model in the loop.
- **SQLite for sessions and memory.** One local file, full-text search over past sessions, a capped memory so context cannot grow without bound. No server, no account.
- **Frozen contracts.** The driver protocol, provider config, schema, skill format and permission policy are versioned documents in `docs/contracts/`, changed only with a version bump.

**Outcome.** Phase 0 is complete and Phase 1 slices 1.1–1.7 are implemented: provider and agent loop, TUI, tool registry, store and memory, driver, skills, and the safety layer. Honest gaps: no baseline runs have been made yet, no learning pass has run, and no Phase 1 exit acceptance is recorded. There are no users to claim — the record is the code, the tests and CI.

**Next.** Baseline runs, then the self-improving loop (skills the agent writes and improves, measured against the baseline) — see [Status and Roadmap](#status-and-roadmap).

## Workflow

```mermaid
flowchart TD
    A[You describe a task in the TUI] --> B[Agent loop in defter-core]
    B --> C[Model call to your OpenAI-compatible endpoint]
    C --> D{Tool requested?}
    D -- No --> E[Reply in the transcript]
    D -- Yes --> F{Permission policy}
    F -- Denied --> E
    F -- Allowed --> G[Snapshot, then run the tool]
    G --> H[Diff review / rollback if needed]
    H --> B
    B --> I[(SQLite: sessions + capped memory)]
```

The same tool surface is available without the TUI: an external coding agent speaks JSON-RPC over stdio to `defter-driver`, and the policy gate applies identically.

## Architecture

| Member | Role |
|---|---|
| `crates/defter-core` | UI-free library — the only place the loop lives: provider, tools, store and memory, driver, skills, safety |
| `crates/defter-tui` | Thin binary: full-screen ratatui TUI, single render thread, virtualised transcript |
| `crates/defter-driver` | Thin binary: stdio JSON-RPC tool executor, no model call inside |
| `crates/defter-cli` | Thin binary `defter`: `--help` / `--version`, wires the others |

Stack choices, one line each: **tokio** for the async loop; **ratatui + crossterm** for the terminal UI; **rusqlite** (bundled SQLite with FTS5) for sessions and search; **clap** for the CLI surface; **reqwest with rustls** for provider calls. Edition 2024, toolchain pinned in `rust-toolchain.toml`.

Data flow: your prompt and the tool results go to the endpoint you configured — that is the only network destination the agent loop needs. Sessions, memory and snapshots stay in local SQLite and files. Nothing is sent anywhere else by design; verify it in `crates/defter-core` rather than taking this paragraph on trust.

Principles the build enforces: policy before action (permission gate in the safety layer), snapshot before change (rollback path), contracts before code (frozen documents in `docs/contracts/`), and one local gate that CI calls unchanged (`scripts/ci.sh`), so local and remote checks cannot drift apart.

## Quick Start

Prerequisites: Rust **1.100.1** (pinned in `rust-toolchain.toml`; `rustup` will honour the pin), with `~/.cargo/bin` on `PATH`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Build and check the three entry points:

```sh
cargo build
cargo run -q -p defter-cli -- --help
cargo run -q -p defter-cli -- --version
cargo run -q -p defter-tui -- --smoke-test   # one frame, no TTY, exit 0
cargo run -q -p defter-driver -- --protocol-version
```

Then the interactive UI (`q`, `Esc` or `Ctrl-C` to quit):

```sh
cargo run -q -p defter-tui
```

For a live session you need an OpenAI-compatible endpoint and its key, configured as described in `docs/contracts/02-provider-config.md`. Keep the key in your environment or a secret store — never in the repository.

Static release builds:

```sh
cargo build --release
cargo build --release --target x86_64-unknown-linux-musl
cargo build --release --target aarch64-unknown-linux-musl
```

The aarch64 build is smoke-tested by CI on a native arm64 runner; locally it needs Zig on `PATH` plus `qemu-aarch64`, or aarch64 hardware (`scripts/aarch64-smoke-test.sh`).

**First failure most people hit:** the musl target is not installed. Fix: `rustup target add x86_64-unknown-linux-musl` (and the aarch64 target if you need it), then rebuild.

## Standard Procedure

A typical session: start the TUI in the project you want to work on, describe the task, watch the transcript as tools are proposed, approve or deny anything the policy escalates, and review the diff before accepting changes. Past sessions remain searchable from the local store, so a later session can recall what an earlier one did.

Driving it from another agent: launch `defter-driver`, speak the JSON-RPC protocol in `docs/contracts/01-driver-protocol.md`, and treat the policy responses as part of the protocol — a denial is an answer, not an error to retry around.

## Configuration, Privacy and Safety

- **Provider:** endpoint and key per `docs/contracts/02-provider-config.md`. No key configured means no live model call; help, version and smoke-test paths still work.
- **Permission policy:** `docs/contracts/05-permission-policy.md` defines what runs freely, what needs approval, and what is refused. The gate sits in the safety layer, in front of every tool.
- **Snapshots and rollback:** changes are snapshotted so a bad edit can be undone; diff review shows what changed.
- **Privacy:** sessions and memory are a local SQLite database. Prompts and tool results go to the endpoint you configured and nowhere else by design. There is no telemetry service in the tree.
- **Secrets:** keys belong in the environment or a secret store, never committed. Example configuration uses placeholders only.

## Repository Map

| Path | What it owns |
|---|---|
| `crates/` | The four workspace members above |
| `docs/contracts/` | Frozen contracts v1.0: driver protocol, provider config, SQLite schema, skill frontmatter, permission policy |
| `docs/phase0/` | Scope lock, approvals, toolchain and workspace records |
| `docs/phase1/` | Phase 1 prompt, checkpoints, dependency justifications, size account |
| `docs/deferred/` | Deferred features and the mistakes/lessons record |
| `seed/` | Approved seed: identity, memory and baseline definitions |
| `skills/` | The repo skill set the agent loads |
| `bench/` | Benchmark harness configuration and fixtures; never compiled into the binary |
| `scripts/` | `ci.sh` (the gate), release build, aarch64 smoke test, driver smoke test |

## Development

The gate is one script, locally and in CI:

```sh
./scripts/ci.sh
```

It runs formatting check, clippy with warnings denied, the clean-room grep, `cargo audit`, `cargo deny check`, the test suite (`cargo-nextest` if installed, else `cargo test`), the TUI smoke test, and a release build with a binary-strings scan. CI (`.github/workflows/ci.yml`) installs the same pinned tools and calls the same script on every pull request, plus the aarch64 musl smoke test on a native arm64 runner.

## Status and Roadmap

| Item | State |
|---|---|
| Version | 0.1.0 |
| Phase 0 | Complete |
| Phase 1 (slices 1.1–1.7) | Implemented; exit acceptance not yet recorded |
| Baseline runs | Not yet made |
| Learning pass | Not yet run (Phase 2) |
| Platforms | Linux x86_64 musl; aarch64 musl smoke-tested in CI |

Roadmap, as intentions rather than promises: record the Phase 1 exit, run the baselines in `seed/baseline.md`, then build the self-improving loop against those baselines. Deferred items are listed in `docs/deferred/DEFERRED_FEATURES.md`.

Releases: see the [releases page](https://github.com/ArchibongHQ/defter-code/releases) for downloadable builds.

## Contributing

Issues and pull requests are welcome. Keep changes surgical, run `./scripts/ci.sh` before opening a pull request, and do not change a frozen contract in `docs/contracts/` without a version bump and a discussion first. A failing gate is fixed, never weakened to go green.

## Licence

MIT. You may use, copy, modify and distribute this software, including commercially, provided the copyright and permission notices are kept. Full text in [`LICENSE`](LICENSE).

Maintained by Peter Archibong (ArchibongHQ).
