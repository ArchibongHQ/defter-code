# Comparison targets (recorded as data, not code)

The benchmark compares DefterCode against two reference harnesses
(plan section 7, decision recorded 3 Dec 2026). Their names appear in
this note and in `harness_commands.json` (configuration data) only.
The runner code loads harness ids generically and hard-codes no
upstream name. No upstream code, prompts, or strings are in this
harness — clean-room rule (plan section 1.3).

| Harness | Pinned version (plan §7.1 rule 5) | Status on this box, 3 Dec 2026 |
|---|---|---|
| OpenCode | **v2.4.4** | Installed: `~/workspace/tools/opencode/opencode`, `--version` v2.4.4, 255 MB on disk, cold load 0.554 s / warm 0.25–0.28 s (install agent, verified). Official release tarball, checksum verified. |
| Hermes Agent | **v0.23.6** | Source-only distribution (zero binary assets in the v0.23.6 release). How it is invoked on this box must be confirmed before the first real run — see `harness_commands.json`. |

Re-verify both versions at benchmark time; if a newer stable exists,
record the newer one (plan §7.1 rule 5) and update this note.

## Free-model note (verified 3 Dec 2026, live Zen catalog check)

The free model `muse-spark-1.3-contributor-free` NO LONGER EXISTS in
the Zen catalog. The catalog lists 108 models, 9 free
(mimo-v2.6-flash, deepseek-v4.1-flash, iceman, flint-40b,
nemotron-3.5-super-vl, jev-1.13, nemotron-3.5-lightning, hy4-flash,
seaglass-alpha), zero Muse free. `muse-spark-1.3` exists but is paid
($1.25/1M input, $4.25/1M output — same as Meta Model API Spark).

Consequence for this benchmark: free-tier models are excluded by
rule (plan §7.1 rule 3) and the runner refuses them. The benchmark
model is a parameter (`--model`); the recommended value is
`muse-spark-1.3` via the Meta Model API (plan §9.2 decision 2,
undecided until Peter supplies a key — decision 1). No key exists,
no key is created, bought, or entered by this harness.

## Addendum — expanded scope, slice 1.8 (3 Dec 2026, Peter ~18:18 WAT)

The expanded comparator set is listed in the table below (the prior
set is kept above for the record only). Full availability table,
numbers, and the REA hardening facts are in
`docs/phase1/BENCHMARK.md` (the first-run record, PRELIMINARY for
DefterCode-own numbers pending 1.9/1.10 re-measurement).

| Harness | Version | Status 3 Dec 2026 |
|---|---|---|
| Codex | 0.164.0-alpha.9 | Installed `/opt/hatch-image/bin/codex`; AUTH_FAILED (Meta key unset). NOT RUN. |
| Claude Code CLI | 2.1.335 | Downloaded only (420,069,944 B, SHA-256 `bddfd854…`); `--version` verified on a throwaway copy, `-p` → "Not logged in · Please run /login" (exit 1). NOT RUN. |
| Claude Code Desktop | 18.19841.1 | Unpacked (668 MB), NOT installed — not a runnable comparator. |
| OpenCode | v2.4.4 | Installed; no authenticated integrations; `run` hangs with no output (60 s timeout). NOT RUN. |
| Muse harness | (this runtime) | No CLI binary; Mode B baseline via the driver. |
| Hermes | v0.23.6 | Source-only; not in the expanded set. |

Runner changes in 1.8: `harness_commands.json` gains entries for the
three new comparators (all UNVERIFIED, `verified: false`);
`run_bench.py` `harness_version()` now reports NOT EXECUTABLE instead
of crashing on a mode-660 reference binary; new measurement scripts
`measurement/driver_m1.py` (Mode B m1) and
`measurement/load_latency.py` (hyperfine substitute — hyperfine is not
installed on this box). Known runner gap (1.8): templates pass
`{prompt_file}` as an argument, but no harness takes a prompt-file
flag in that position — the runner needs a per-harness prompt-passing
mechanism before any Mode A multi-turn run. Also: the Phase 0
deftercode template's `--print` flag does not exist — the landed CLI
is the `print` subcommand (`defter print --mock …`).
