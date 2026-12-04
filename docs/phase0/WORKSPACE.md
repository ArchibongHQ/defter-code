# DefterCode Phase 0 — Slice 0.2: Cargo workspace skeleton

Date: 3 Dec 2026 (WAT)
Staging: `~/workspace/scratch/deftercode-phase0-2026-12-03/slice-0.2-workspace/`
Plan ref: `~/workspace/scratch/deftercode-plan-2026-12-03/DEFTERCODE_PLAN.md`
§5 Phase 0 slice 0.2, §2.2 pinned stack, §2.3 TUI rules.
Toolchain: slice 0.1 (`../slice-0.1-toolchain/TOOLCHAIN.md`) — Rust 1.100.1,
musl targets installed, `cross` 0.2.5, `cargo-dist` 0.34.0.

## 1. What was built

Complete, buildable repo tree, ready for the coordinator to copy into
`~/workspace/deftercode/` (copy everything **except `target/`** — it is
1.3 GB of build artefacts, gitignored, and rebuilds from `Cargo.lock`).

```
Cargo.toml                  workspace: resolver = "3", edition 2024, members below
Cargo.lock                  committed (215 crates), do NOT ignore
rust-toolchain.toml         channel 1.100.1, musl targets, rustfmt + clippy
.cargo/config.toml          rustflags -C link-self-contained=yes for both musl targets
deny.toml                   cargo-deny 0.22.3 config (licence allowlist gate)
.gitignore                  target/ only — Cargo.lock is COMMITTED
LICENSE                     MIT (see §6 flag for Peter)
README.md                   what it is, Phase 0 status, build/run/CI
scripts/ci.sh               local CI (no remote yet, so no Actions run)
crates/defter-core/         UI-free lib; stub modules llm/tools/store/skills/memory/driver,
                            each with a TODO marker + status(), no feature code
crates/defter-tui/          thin binary; empty TUI (one frame) + --smoke-test
crates/defter-driver/       thin binary; stub only, --protocol-version prints 1
crates/defter-cli/          thin binary `defter`; --help/--version, subcommands
                            version | tui [--smoke-test] | driver
```

Clean-room: all code written from the plan; no copied code, no upstream
names/strings/endpoints anywhere in the repo files.

## 2. Members and tests

| Member | Tests |
|---|---|
| defter-core | 2: version is 0.1.0 / Phase 0; all six stub modules present |
| defter-tui | 2 lib tests: TestBackend frame drawn, non-empty, 80x24; smoke test exits ok with no TTY. Plus 1 bin test: `--smoke-test` parses |
| defter-driver | 1 bin test: `--protocol-version` parses |
| defter-cli | 2 bin tests: bare parse; `tui --smoke-test` parses |

Total: **8 tests, 8 passed** (nextest, see §4).

## 3. Dependency versions actually used

Pinned per plan §2.2; 0.x crates minor-pinned (`=0.30.2`, `=0.29.0`).
Resolved versions are from `Cargo.lock` (3 Dec 2026). No pinned version
was unavailable — nothing was substituted.

| Crate | Pin in root Cargo.toml | Resolved in Cargo.lock |
|---|---|---|
| ratatui | `=0.30.2` | 0.30.2 |
| crossterm | `=0.29.0` | 0.29.0 |
| clap (derive) | `4` | 4.6.10 |
| serde (+derive) | `1` | 1.0.229 |
| serde_json | `1` | — not in lock yet (see note) |
| tokio (rt-multi-thread, macros, process, fs, time, sync) | `1` | — not in lock yet (see note) |
| anyhow | `1` | 1.0.105 |
| tracing | `0.1` | 0.1.44 |
| tracing-subscriber (env-filter, fmt) | `0.3` | 0.3.23 |
| thiserror | `2` | — pin deferred to Phase 1 (see note) |

NOT added (Phase 1, per plan): async-openai, rusqlite, tantivy, reqwest.

**Note — pins without a consumer yet.** `tokio`, `serde_json` are pinned in
`[workspace.dependencies]` but no Phase 0 member uses them, so cargo does
not resolve them into `Cargo.lock` and emits 3 `unused workspace
dependency` warnings (`tokio`, `serde`, `serde_json`) on every build. That
is expected Phase 0 noise, documented here rather than hidden: the pins
stay (the task requires them pinned), members declare a dependency only
when they use it, and the warnings disappear as Phase 1 slices consume
them. `thiserror 2.x` is not even pinned yet: no member uses it, and an
unused workspace pin would only add a fourth warning — it is added to
`[workspace.dependencies]` by Phase 1 slice 1.1 with the core error types
(comment in root `Cargo.toml` says so). `thiserror 1.0.69` and `2.0.21`
still appear in the lock as transitive deps of other crates.
Members also carry `publish = false` (binaries, never published crates);
that is what lets cargo-deny's `allow-wildcard-paths` exempt the
intra-workspace path deps (see §5).

Release profile (root `Cargo.toml`, plan §2.2/§2.6):
`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`,
`panic = "abort"`.

## 4. Build / CI commands

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo build                                  # gnu dev
cargo build --release                        # gnu release
cargo build --release --target x86_64-unknown-linux-musl
cargo run -q -p defter-cli -- --help
cargo run -q -p defter-tui -- --smoke-test   # no TTY needed, exit 0
./scripts/ci.sh                              # fmt, clippy, clean-room grep,
                                             # audit, deny, nextest, smoke test
```

## 5. Verification outputs (verbatim, condensed)

### cargo build (gnu, dev) — green

```text
Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.70s
```

(plus the 3 expected unused-workspace-dependency warnings, §3.)

### cargo build --release --target x86_64-unknown-linux-musl — green

```text
Finished `release` profile [optimized] target(s) in 2m 48s
```

```text
$ file target/x86_64-unknown-linux-musl/release/defter \
       target/x86_64-unknown-linux-musl/release/defter-tui \
       target/x86_64-unknown-linux-musl/release/defter-driver
defter:        ELF 64-bit LSB pie executable, x86-64, static-pie linked, stripped
defter-tui:    ELF 64-bit LSB pie executable, x86-64, static-pie linked, stripped
defter-driver: ELF 64-bit LSB pie executable, x86-64, static-pie linked, stripped
```

Sizes (stripped musl release): `defter` 1,296,504 B; `defter-tui` 828,248 B;
`defter-driver` 602,808 B — all far under the Phase 1 ≤15 MB target.
GNU release: `defter` 1,201,104 B; `defter-tui` 730,864 B;
`defter-driver` 509,024 B.

### cargo fmt --check — green (`FMT_OK`); cargo clippy -- -D warnings — green

```text
Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.00s
```

### cargo test --workspace — 8 passed (also via nextest, below)

```text
running 2 tests — test result: ok. 2 passed (defter-core)
running 2 tests — test result: ok. 2 passed (defter-tui lib)
running 1 test  — test result: ok. 1 passed  (defter-tui bin)
running 2 tests — test result: ok. 2 passed (defter-cli bin)
running 1 test  — test result: ok. 1 passed  (defter-driver bin)
```

### cargo nextest run --workspace — 8/8 passed

```text
Nextest run ID 70c7ebf0-f6da-4a8a-85e0-0210b6eb0fc8 with nextest profile: default
    Starting 8 tests across 5 binaries
        PASS [   0.016s] (1/8) defter-core tests::modules_are_present_as_stubs
        PASS [   0.019s] (2/8) defter-core tests::version_is_phase_zero
        PASS [   0.024s] (3/8) defter-cli::bin/defter tests::cli_parses_no_subcommand
        PASS [   0.029s] (4/8) defter-cli::bin/defter tests::cli_parses_tui_smoke_test
        PASS [   0.014s] (5/8) defter-driver::bin/defter-driver tests::cli_parses_protocol_version_flag
        PASS [   0.014s] (6/8) defter-tui::bin/defter-tui tests::cli_parses_smoke_test_flag
        PASS [   0.026s] (7/8) defter-tui tests::smoke_test_exits_ok_without_tty
        PASS [   0.022s] (8/8) defter-tui tests::test_backend_frame_is_non_empty
     Summary [   0.048s] 8 tests run: 8 passed, 0 skipped
```

### TUI smoke test — exit 0 (gnu dev, gnu release, and musl release binaries)

```text
$ ./target/release/defter-tui --smoke-test
defter-tui smoke test ok: one frame drawn, terminal restored
SMOKE_EXIT:0
```

### CLI --help / --version — working

```text
$ ./target/release/defter --help
DefterCode — a lean Rust coding agent
Usage: defter [COMMAND]
Commands:
  version  Show the core library description (Phase 0 stub)
  tui      Launch the full-screen TUI (Phase 0: empty TUI)
  driver   Run agent-driver mode (Phase 0 stub — no protocol yet)
  help     Print this message or the help of the given subcommand(s)
$ ./target/release/defter --version
defter 0.1.0
$ ./target/release/defter-driver --protocol-version
driver protocol_version: 1
```

### cargo audit — green (with a documented flag)

```text
$ cargo audit --no-yanked
    Fetching advisory database from `https://github.com/RustSec/advisory-db.git`
      Loaded 1597 security advisories (from /home/hatch/.cargo/advisory-db)
    Scanning Cargo.lock for vulnerabilities (215 crate dependencies)
AUDIT_NOYANKED_EXIT:0
```

No vulnerabilities reported. `--no-yanked` is used because the plain
`cargo audit` yanked check times out on this egress: two full runs both
produced 210 `couldn't check if the package is yanked: registry: request
could not be completed in the allotted timeframe` errors (exit code was
still 0, but the yanked verdict was not actually obtained). Yanked
coverage is instead provided by `cargo deny check` (advisories: ok, below),
which passed without registry timeouts. `scripts/ci.sh` records this and
uses `--no-yanked` — it does not fake a yanked pass.

### cargo deny check — green, all four checks ok

```text
advisories ok, bans ok, licenses ok, sources ok
DENY_EXIT:0
```

Warnings only (do not fail the check): 7 `license-not-encountered`
warnings for allowlisted licences no current crate uses (BSD-2/3-Clause,
CC0-1.0, ISC, MPL-2.0, Unicode-DFS-2016, Unlicense) and 3 `duplicate`
warnings (`syn` 2.0.119/3.0.10 — clap_derive moved to syn 3 while the
ratatui/tracing derive stack is on syn 2; `windows-link`/`windows-sys`
0.61/0.101 — Windows-only target deps). The allowlist is deliberately
kept broad for Phase 1 deps; tighten it if the warnings become noise.

### Clean-room grep — no matches

```text
== clean-room grep ==
clean-room grep: no matches
```

Run with `-w` (word-boundary) over the tree, excluding `target/` and
`Cargo.lock`. **Coordinator action:** the plan's §1.3 pattern as written
(without `-w`) false-positives on ordinary words such as "frozen" and
"synchronous" — the plan should be corrected to the `-w` form used here.
`scripts/ci.sh` builds the pattern from string fragments so the script
itself does not self-match (the first CI run failed exactly that way:
the literal pattern in the script matched the script).

### Full CI script — PASS

```text
$ ./scripts/ci.sh
== cargo fmt --check ==
== cargo clippy -- -D warnings ==
== clean-room grep ==
clean-room grep: no matches
== cargo audit ==
    Loaded 1597 security advisories ... Scanning Cargo.lock for vulnerabilities (215 crate dependencies)
== cargo deny ==
advisories ok, bans ok, licenses ok, sources ok
== tests ==
     Summary [   0.033s] 8 tests run: 8 passed, 0 skipped
== TUI smoke test (no TTY) ==
defter-tui smoke test ok: one frame drawn, terminal restored
CI PASS
CI_EXIT:0
```

## 6. Caveats / things that did NOT pass

1. **aarch64-unknown-linux-musl release build FAILS on this box** (recorded
   as untested, per the task). The link step invokes the host `/usr/bin/ld`
   via gcc, which rejects aarch64 flags:
   ```text
   = note: /usr/bin/ld: unrecognized option '--fix-cortex-a53-843419'
           collect2: error: ld returned 1 exit status
   error: could not compile `defter-cli` (bin "defter") due to 1 previous error
   ```
   Self-contained linking works for x86_64-musl but does not take effect
   for the aarch64 target here. aarch64 needs `cross` + a container engine
   (none installed — slice 0.1 caveat 3) or CI. The target stays listed in
   `rust-toolchain.toml` (installed, slice 0.1); do not claim an aarch64
   binary exists.
2. **No container engine, no musl-gcc** (slice 0.1 caveats, unchanged):
   pure-Rust musl only in Phase 0. Any C dependency (e.g. `git2` in
   Phase 1.3) will need `cross`/CI.
3. **crates.io index is slow** (slice 0.1 caveat 1, unchanged): the first
   `cargo build` took ~3 min mostly on index/deps fetch; `cargo audit`'s
   yanked check times out (see §5). CI tools were therefore installed
   from prebuilt GitHub release binaries, not `cargo install` — see §7.
4. **`deny.toml` was rewritten for cargo-deny 0.22**: the keys `deny`,
   `default`, `copyleft` under `[licenses]` were removed upstream (PR
   #611); the first version of this file failed config validation and was
   replaced with the 0.22 schema (allowlist + confidence-threshold +
   exceptions). The allowlist is now the whole licence gate.
5. **`.cargo/config.toml` correction**: there is no `link-self-contained`
   config key — the first version of the file errored with `expected a
   table, but found a string for target.x86_64-unknown-linux-musl.
   link-self-contained`. It is a rustc `-C` flag, now set via
   `rustflags = ["-C", "link-self-contained=yes"]` per musl target.
   (x86_64-musl builds only succeeded after this fix.)
6. **Licence choice is MIT as the plan's clean-room default — FLAG FOR
   PETER TO CONFIRM AT PHASE 0 EXIT.** `LICENSE` is the standard MIT text,
   copyright Defter Technologies 2026. No other licence was invented.
7. **Interactive TUI quit keys (q / Esc / Ctrl-C) were not exercised
   live** — there is no interactive terminal in this environment. The
   event-loop code paths are the standard crossterm key-match arms, and
   the smoke test + TestBackend frame test cover draw/restore; a live
   quit-key check belongs to the coordinator / `/qa` on a real terminal.
8. **No GitHub Actions run exists** — there is no remote yet.
   `scripts/ci.sh` is the CI until a remote exists; the coordinator adds
   the Actions workflow then (it should just call `scripts/ci.sh`).

## 7. CI tools (installed, pinned, prebuilt — no cargo install)

Installed into `~/.cargo/bin` from official GitHub release binaries
(GitHub downloads are fast here; `cargo install` stalls on the slow
crates.io index — slice 0.1 caveat 4). Tarballs were downloaded to
`/tmp/ci-tools/` (ephemeral; not kept).

| Tool | Version | Source |
|---|---|---|
| cargo-audit | 0.23.0 (`cargo-audit-audit 0.23.0`) | RustSec/rustsec release `cargo-audit/v0.23.0`, `cargo-audit-x86_64-unknown-linux-musl-v0.23.0.tgz` |
| cargo-deny | 0.22.3 | EmbarkStudios/cargo-deny release `0.22.3`, `cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz` |
| cargo-nextest | 0.9.152 | nextest-rs/nextest release `cargo-nextest-0.9.152`, `cargo-nextest-0.9.152-x86_64-unknown-linux-musl.tar.gz` |

No `cargo install` was needed for any of them, so the index-slowness
fallback in `scripts/ci.sh` (cargo test if nextest is missing) was never
triggered — nextest is installed and CI uses it. The fallback stays in
the script for machines without nextest.

## 8. Files delivered (staging only — coordinator integrates)

All under `~/workspace/scratch/deftercode-phase0-2026-12-03/slice-0.2-workspace/`:
`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo/config.toml`,
`deny.toml`, `.gitignore`, `LICENSE`, `README.md`, `scripts/ci.sh`,
`crates/defter-core/`, `crates/defter-tui/`, `crates/defter-driver/`,
`crates/defter-cli/`, this `WORKSPACE.md`. Nothing was written to
`~/workspace/deftercode/` or any other slice's directory. No LLM call,
no tool execution, no API key was used.
