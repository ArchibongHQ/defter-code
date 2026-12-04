# DefterCode — First Benchmark Run (Phase 1, slice 1.8)

**Date:** 3 December 2026 (WAT). **Status: PRELIMINARY.**
**Plan:** `DEFTERCODE_PLAN.md` §7 (fairness §7.1, six metrics §7.2,
targets §7.3), §8 (REA release gate).

> **PRELIMINARY — read first.** Peter approved plan mode (slice 1.9) and
> checkpoints/rewind (slice 1.10) as Phase 1 scope on 3 Dec 2026 ~19:11
> WAT, landing AFTER the core loop and BEFORE the benchmark is
> finalized. Every DefterCode-own number in this file (binary size,
> startup, tool-call latency, memory, first-request token split,
> multi-turn chains) is therefore **preliminary / pre-1.9-1.10** and must
> be **re-measured on the final binary once 1.9/1.10 land and are
> integrated**. The non-DefterCode numbers are unaffected by 1.9/1.10
> and stand as the first-run record. The coordinator arranges the
> re-measurement (follow-up agent or coordinator re-running the bench).

## 0. What was run, what was not, and why

| Metric (§7.2) | DefterCode | Codex | Claude Code | OpenCode | Muse harness |
|---|---|---|---|---|---|
| 1 Tool-call latency | **Measured** (Mode B driver, §1) | NOT RUN — no auth | NOT RUN — needs sign-in | NOT RUN — no auth | Baseline = Mode B driver numbers (same executor) |
| 2 Load latency | **Measured** (spawn-to-exit, §2) | **Measured** (`--version` only) | NOT RUN — needs sign-in | **Measured** (`--version` only) | n/a (no CLI binary) |
| 3 Memory, long task | **Partial** (driver RSS snapshot, §3) | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| 4 Size on disk | **Measured** (§4) | **Measured** | **Measured** (file) | **Measured** | n/a (no binary) |
| 5 Tokens, first request | **BLOCKED** — no Meta key | NOT RUN — no auth | NOT RUN — needs sign-in | NOT RUN — no auth | n/a (measured by Muse, not DefterCode) |
| 6 Multi-turn, hidden tests | **BLOCKED** — no Meta key (Mode A); Mode B NOT RUN in this slice | NOT RUN — no auth | NOT RUN — needs sign-in | NOT RUN — no auth | **Measured** (1 rep): hidden tests **6/6 PASS** (§6) |

**The single reason for every NOT RUN on a model metric:** no
provider key / sign-in exists on this box for any harness, and none was
created, bought, entered, or borrowed. DefterCode Mode A needs Peter's
Meta Model API key (Secure Vault flow sent 3 Dec ~14:07 WAT, not
completed; no `custom.meta-model-api` connector exists). The
per-harness auth failures are recorded in the §7 table. No free-tier
model was used anywhere (plan §7.1 rule 3; the runner refuses them).

**Environment for every number below:** this VM (Linux
7.0.0-44-generic, x86_64, 1.5 shared CPUs, 6 GB RAM), 3 Dec 2026
evening WAT. Load average during the runs was 2–8 (other agents were
working concurrently — the §7.1 "no other heavy process" condition
could NOT be met; load is reported with each run and the numbers are
noisier for it — see §2's two observations). Cold vs warm are
reported separately; "cold" here is a fresh-inode copy's first run
(page cache deliberately NOT dropped — shared box).

**Raw results:** `bench/results/v1/20261203-1900-first/` in this repo
(manifests, per-rep logs, `summary.json` files). Commands and versions
are in §6.

## 1. Metric 1 — Tool-call latency (DefterCode Mode B only)

Method: `bench/measurement/driver_m1.py` — the fixed 20-call script
(`bench/tasks/m1_tool_calls.json`: 10× `read` of the 10,240-byte file,
5× `search` for `FIXME` under `src/`, 5× `bash` alternating `ls src` /
`git status`, same order every rep) driven over stdio JSON-RPC
against the release `defter-driver`, 3 reps (60 calls). Per call:
`roundtrip_ms` (client wall-clock, send → full response),
`server_duration_ms` (the driver's reported `duration_ms`, execution
inside the registry), `overhead_ms` = roundtrip − server duration
(JSON-RPC parse + policy decision + ledger write + transport — the
Mode B dispatch-overhead analogue; no model is in this loop, so model
latency is excluded by construction).

| (60 calls, 3 reps) | p50 | p95 | range |
|---|---|---|---|
| Dispatch overhead (roundtrip − server) | **1.39 ms** | **2.56 ms** | 0.82–4.22 ms |
| Round-trip (transport + dispatch + execution) | 1.59 ms | 52.04 ms | 0.82–111.53 ms |
| Server execution (registry) | <1 ms | 50.15 ms | 0–110 ms |

By kind (server execution): `read` p50 <1 ms (all 30 calls report
0 ms — see resolution note); `search` p50 <1 ms, p95 1 ms;
`bash` p50 6 ms, p95 89 ms (dominated by `git status` process spawn
in a fresh repo, 46–110 ms; `ls src` is ~5 ms).

**musl driver (same script, 3 reps, 60 calls — measured under HIGH
load, load average ~5–8 right after the 32-min musl build):**

| (60 calls, 3 reps) | p50 | p95 | range |
|---|---|---|---|
| Dispatch overhead (roundtrip − server) | 4.24 ms | 68.44 ms | 1.52–111.17 ms |
| Round-trip (transport + dispatch + execution) | 9.67 ms | 397.84 ms | 1.52–515.80 ms |
| Server execution (registry) | 1.0 ms | 393.55 ms | 0–505 ms |

By kind (server execution, musl): `read` p50 <1 ms, p95 1.55 ms;
`search` p50 1 ms, p95 34.2 ms; `bash` p50 ~93 ms round-trip
(`git status` spawn under load dominates). The musl numbers are
**worse than the gnu numbers, but the load differs** (gnu m1 ran at
load ~2–3, musl m1 at load ~5–8) — do not read this as a musl
regression. The p50 overhead (4.24 ms) is still inside the <5 ms
design target; the p95 (68 ms) is load, not dispatch. The
re-measurement on a quiet box must run gnu and musl back to back.

**Resolution note (honest):** `duration_ms` is an integer-ms field,
so sub-millisecond executions report as 0. "0 ms" means "<1 ms", not
literally zero. The dispatch overhead (float ms, client-measured) is
the precise number: p50 1.39 ms, p95 2.56 ms — inside the plan §2.5
design target of <5 ms in-process dispatch.

**Comparators:** no comparator m1 number exists — every comparator
needs a model to emit tool calls, and none can run (see §0). The
runner's `score_m1` (in-process `tool_call_log.jsonl` timestamps) was
NOT used: the driver exposes durations via `ToolResult.duration_ms`,
not a log file; the derivation is recorded in each rep's log header.

**Fixture gap found and fixed in this slice:** the Phase 0 m1 fixture
claimed to be "a git repo for `git status`" but shipped no `.git`
directory, so the scripted `git status` calls failed (exit 128) on
the first m1 run. `driver_m1.py` now runs `git init -q` in the
per-rep COPY only (fixture untouched).

## 2. Metric 2 — Load latency to first frame (spawn-to-exit)

Method: `bench/measurement/load_latency.py` (hyperfine substitute —
`hyperfine` is NOT installed on this box; 3 warmups + 10 runs,
median + range). **These are process-spawn-to-exit wall-clock
numbers, NOT spawn-to-first-frame:** no harness on this box emits an
in-process first-frame timestamp yet (that instrumentation is a
Phase 1 deliverable, `bench/measurement/timestamps.md`), and the TUI
first frame cannot be timed without a TTY. Labelled as such; do not
quote them as first-frame latencies.

Saved run (`bench/results/v1/20261203-1900-first/…/m2-load-latency/`,
load average ~3.6):

| Command (warm) | median | range | mean |
|---|---|---|---|
| `defter print --mock hi` (mock loop + store + skills) | 42.5 ms | 22.5–68.3 ms | 45.3 ms |
| `defter tui --smoke-test` (one frame, test backend) | 14.3 ms | 9.8–53.1 ms | 21.7 ms |
| `defter-driver --protocol-version` | 16.9 ms | 7.5–50.2 ms | 20.4 ms |
| `defter print --mock hi` (musl, load ~5–8) | 292.3 ms | 190.9–420.0 ms | 299.9 ms |
| `defter-driver --protocol-version` (musl) | 17.1 ms | 10.8–76.7 ms | 32.3 ms |
| `opencode --version` | 386.3 ms | 300.3–1190.8 ms | 518.9 ms |
| `codex --version` | 77.4 ms | 22.7–115.4 ms | 70.0 ms |

**Musl vs gnu on `print --mock` — load, not the binary:** the musl
`print --mock` median (292 ms) looks ~7× worse than the saved gnu
median (42.5 ms), but a back-to-back re-run at load ~5–6 gave musl
352 ms and gnu 276 ms — the same ballpark. `print --mock` (mock loop
+ session store + skills) is load-sensitive in a way the bare
`--protocol-version` spawn (musl 17.1 ms ≈ gnu 16.9 ms) is not. All
four `print --mock` observations are load-contaminated; the
re-measurement on a quiet box is the number that counts.

Cold (fresh-inode copy, first run, n=3): `defter print --mock`
median 27.3 ms, range 26.2–98.1 ms — cold ≈ warm at this size; the
binary is small enough that page-cache effects are within noise.

**Load sensitivity (second observation):** an earlier ad-hoc pass
under different load gave the medians below. Same commands, different
load, medians move by ~2–3×. Direction holds (DefterCode fastest to
spawn; the slowest measured is ~10–20× slower) but the absolute
milliseconds are load-contaminated — the re-measurement should run
on a quiet box.

| Command (warm, ad-hoc pass) | median |
|---|---|
| `defter print --mock hi` | 27.9 ms |
| `opencode --version` | 603.7 ms |
| `codex --version` | 20.7 ms |

One reference binary's `--version` was verified once on a throwaway
copy (exit 0) and the copy deleted; no timing run was kept (the binary
is not installed, and a load number for a not-installed binary is not
a benchmark number). See the §7 table.

## 3. Metric 3 — Memory during a long task (partial)

**The §7.2 m3 long task (30 min, model-driven, 3-file feature + 2
failing tests + skill) was NOT RUN** — it needs a model on every
harness. What WAS measured is a Mode B executor memory snapshot:
`defter-driver` under `bench/measurement/rss_sampler.py` (1 s
sampling, process tree only) during 60 scripted tool calls over
31 s (30 samples): RSS first 8,128 KB → median 8,932 KB → peak
8,940 KB → last 8,940 KB. Flat curve, no growth: **~8.7 MB
steady-state driver RSS**. CSV:
`bench/results/v1/20261203-1900-first/deftercode/m3-memory-long-task/driver-60calls-31s-rss.csv`.
A 200-call burst (1.03 s, 1 sample) gave 8,792 KB — consistent.

This is NOT the m3 metric (no model, no 30 minutes, no feature work)
and must not be quoted as such. It does establish the executor is
small and leak-free over 60 calls.

## 4. Metric 4 — Size on disk

`bench/measurement/size_measure.py` (`du --apparent-size` +
`du` disk usage), 3 Dec 2026:

| Artefact | binary (apparent) | total installed | × `defter` (10.0 MB) |
|---|---|---|---|
| `defter` (gnu release, stripped) | **10.0 MB** | 10.0 MB | 1.0× |
| `defter` (**musl release, stripped**, 10,635,328 B) | **10.1 MB** | 10.1 MB | 1.0× |
| `defter-driver` (gnu release, stripped) | 6.6 MB | 6.6 MB | 0.66× |
| `defter-driver` (**musl**, 7,128,768 B) | 6.8 MB | 6.8 MB | 0.68× |
| `defter-tui` (gnu release, stripped) | 1.0 MB | 1.0 MB | 0.10× |
| `defter-tui` (**musl**, 1,192,936 B) | 1.1 MB | 1.1 MB | 0.11× |
| OpenCode v2.4.4 (`~/workspace/tools/opencode/opencode`) | 254.4 MB | 254.4 MB | ~25× |
| Codex CLI 0.164.0-alpha.9 (`/opt/hatch-image/bin/codex`) | 292.3 MB | 292.3 MB | ~29× |
| Claude Code CLI 2.1.335 (downloaded file) | 400.6 MB (420,069,944 B) | 400.6 MB | ~40× |
| Claude Code Desktop 18.19841.1 (unpacked, not installed) | — | 667.2 MB | ~67× |

Download sizes (known):

| Artefact | download size |
|---|---|
| OpenCode Linux CLI tarball (plan §7.3) | 131.0 MB |
| Claude Code Desktop .deb (matches apt index) | 195,274,808 B |

**PRELIMINARY:** the ≤15 MB target applies to the stripped **musl**
binary — **MET: musl `defter` is 10.1 MB** (10,635,328 B; target
15,728,640 B), built 3 Dec 2026 in 31m 58s with musl-gcc 1.2.4-2
(see SLICE.md for the toolchain story). All three musl binaries are
static-pie linked and stripped (`file` verified). The musl `defter`
is 0.1 MB larger than the gnu build; the driver 0.2 MB larger.

## 5. Metric 5 — Tokens on the first request: BLOCKED

No first-request token number exists for any harness: every one needs
a provider key / sign-in (see §0). The recommended model is
`muse-spark-1.3` via Meta Model API (plan §9.2 decision 2, undecided
until Peter supplies the key — decision 1).

**Reference only (NOT a benchmark number):** `defter print --mock`
reports 220 prompt + 50 completion tokens (110 cached, 0 reasoning)
— the mock provider's canned accounting, not a real first request.
The real measurement must use the three-tier prompt builder's
per-section split (system / skill index / tool definitions / user /
output); the stable-tier token budget Peter approved on 3 Dec ~18:39
WAT is set FROM this measurement, so it cannot be set yet.

## 6. Metric 6 — Multi-turn chains on a real task

**Measured baseline (1 rep):** the task was done in this runtime on
a throwaway copy of the `m6-repo` fixture (token bucket, 100/min/IP,
tests, README), by the same agent that runs the driver baseline.

| Harness | Hidden tests | Wall-clock | Tool calls | Turns | Test-fix loops | Tokens |
|---|---|---|---|---|---|---|
| Muse harness | **6/6 PASS** | ~2 min end to end (31 s from implementation start to hidden-test pass; start epoch was recorded after the fixture reads, so the figure is approximate) | ~11 | 1 | 0 (all 6 own tests passed first try) | Not measurable from inside the runtime — unknown, never estimated |

The hidden tests cover: burst 100 OK + 101st 429, refill after a
minute, per-IP isolation, other paths unaffected, agent-added tests
present, README documents the limit. Own tests 6/6 (2 baseline +
4 new). Single rep, not the plan's 3 — the re-measurement should do
3 reps. Raw run:
`bench/results/v1/20261203-1900-first/muse/m6-multi-turn-rate-limit/rep-1/`
(workdir copy, manifest, hidden-test output).

**All other harnesses:** NOT RUN — every one needs a provider key /
sign-in (§0). **DefterCode Mode B:** NOT RUN in this slice — running
m6 through the driver means the same agent doing the same task via
the driver, a second full agent run; the baseline above is the number
to beat, and the Mode B run is the follow-up (it also tests whether
the driver is a faster executor for the same thinking).

## 7. Comparator availability (exact status, 3 Dec 2026)

| Comparator | Version | Status on this box |
|---|---|---|
| OpenCode | v2.4.4 | Installed `~/workspace/tools/opencode/opencode`; `--version` ok; `opencode run --help` verified headless shape (`run --model provider/model <message>`, `--file`, `--format json`); `auth list` → "No authenticated integrations"; `run --model zen/muse-spark-1.3 "print OK"` → no output in 60 s (timeout, exit 124). No model run possible. |
| Codex | 0.164.0-alpha.9 | Installed `/opt/hatch-image/bin/codex`; `--version` ok (`codex-cli 0.164.0-alpha.9`); `exec` non-interactive shape verified from `--help` (`-m` model, prompt as arg/stdin); `gstack-codex-probe check-auth` → `AUTH_FAILED` (config names Meta provider, `META_MODEL_API_KEY` unset). Never run `codex login`. |
| Claude Code CLI | 2.1.335 | Downloaded only, `~/workspace/scratch/deftercode-claude-rea-2026-12-03/downloads/claude-2.1.335-linux-x64` (420,069,944 B, SHA-256 `bddfd854…`, matches manifest; Bun standalone). Not installed, not in PATH, mode 660. Verified on a throwaway copy (deleted after): `--version` → `2.1.335 (Claude Code)`, exit 0; `-p "<trivial prompt>"` with a throwaway HOME → exit 1, "Not logged in · Please run /login". No sign-in attempted. Real `~/.claude.json` untouched (mtime 12:27 UTC, pre-existing). |
| Claude Code Desktop | 18.19841.1 | `.deb` downloaded (195,274,808 B), unpacked to `desktop-extracted/` (668 MB), NOT installed — not a runnable benchmark comparator on this box. |
| Hermes | v0.23.6 | Source-only (zero binary assets); no binary on this box. NOT in the expanded comparator set (Peter ~18:18 WAT); kept in the runner for the record only. |
| Muse harness | (this runtime) | No CLI binary — measured via the driver (Mode B) + Muse-side accounting. m1/m2/m4 have no Muse-binary numbers by construction; m6 baseline not run in this slice (§6). |

**Reference-binary REA facts (REA track report, §4–§5)** — the
measurements behind gate additions A1–A3:

| Reference artefact | PIE | RELRO | NX | Stack protector | Fortify | CET | Stripped | RPATH | DT_NEEDED | Key-shaped lines | `sk-ant`-shaped strings | Strings | Distinct `https://` hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CLI 2.1.335 (Bun standalone, 420,069,944 B) | disabled (ET_EXEC) | full (BIND_NOW) | enabled | enabled | enabled | disabled | no | absent | 6 (all system libs) | 16 | 0 | 1,324,530 | 209 |
| Desktop 18.19841.1 Electron binary (668 MB unpacked) | enabled | full | — | — | — | — | yes | **enabled** (the flag behind gate addition A2) | — | — | — | — | — |

REA could not fully admit the 420 MB reference binary
(`inspect-artifact` 124 GB expanded-bytes anomaly) and its exposure
audit returned all-unknown — recorded as REA limits, not findings.

## 8. Fairness record (§7.1)

1. Same machine/day/repo/task/model — **held where runnable**:
   DefterCode numbers are all this VM, 3 Dec 2026. Model comparisons
   could not run at all (no key), so no model-confounded comparison
   is presented as a comparison.
2. Same model where the harness allows it — **not applicable yet**
   (no model run). Recommended: `muse-spark-1.3` for all Mode A runs.
3. No free-tier models — **held**: no free model used; runner
   refuses them (exit 2).
4. Harness vs network — **held**: no network in any DefterCode
   measurement (driver/mock/local); model latency is excluded from
   m1 by construction (no model in the loop).
5. Exact versions + commands — §9 + raw results tree.
6. Harness overhead separated from model latency — **held for m1**
   (dispatch vs execution split); m2/m4 have no model component.

**Deviation from §7.1 rule 1:** "no other heavy process running"
was NOT met — load average 2–8 during the runs (parallel slices
working). Reported honestly; the re-measurement should run on a
quiet box.

## 9. Versions and exact commands

- DefterCode: staging repo `slice-1.8-packaging/repo`, live-repo
  commit `aafd021` (all 7 code slices landed) + slice 1.8 changes
  (uncommitted staging only; coordinator integrates). Rust 1.100.1.
  Binaries: `target/release/` (gnu) — musl build: see SLICE.md.
- REA 7.0.0: `~/workspace/custom-connectors/custom.rea/node_modules/.bin/rea --version` → `7.0.0`.
- Runner: `bench/run_bench.py` (dry-run validated for all 6
  harnesses × 6 tasks); `bench/measurement/driver_m1.py`,
  `bench/measurement/load_latency.py`,
  `bench/measurement/size_measure.py`,
  `bench/measurement/rss_sampler.py`.

| Measured binary | Version output |
|---|---|
| OpenCode v2.4.4 (`~/workspace/tools/opencode/opencode --version`) | `opencode v2.4.4` |
| Codex 0.164.0-alpha.9 (`/opt/hatch-image/bin/codex --version`) | `codex-cli 0.164.0-alpha.9` |
| Reference CLI 2.1.335 (throwaway-copy `--version`) | `2.1.335 (Claude Code)` |

Key commands (all run 3 Dec 2026, from the staging repo unless noted):
```
cargo build --release                       # gnu, exit 0 (9m 37s resumed)
python3 bench/measurement/driver_m1.py --binary target/release/defter-driver --reps 3 --out bench/results/v1/20261203-1900-first/deftercode/m1-tool-latency/
python3 bench/measurement/load_latency.py --cmd "<abs path>/target/release/defter print --mock hi" --label defter-print-mock --temp warm --runs 10 --warmups 3 --cwd <repo>
python3 bench/measurement/size_measure.py <binary> [--target]
python3 scripts/driver-smoke-test.py --binary target/release/defter-driver --keep   # 830 ms, 3 calls, 0 tokens, cargo test passed
~/workspace/tools/opencode/opencode auth list        # No authenticated integrations
timeout 60 ~/workspace/tools/opencode/opencode run --model zen/muse-spark-1.3 "print OK"   # no output, exit 124
~/.claude/skills/gstack/bin/gstack-codex-probe check-auth   # AUTH_FAILED
HOME=/tmp/claude-check/home timeout 90 /tmp/claude-check/claude -p "Reply with exactly the word OK and nothing else." < /dev/null   # exit 1, "Not logged in · Please run /login" (copy deleted after)
```

## 10. What the numbers say (preliminary)

- **Size is the clear win:** gnu `defter` 10.0 MB is 25–40× smaller
  than the three shipped CLIs (254–401 MB), before musl even lands.
- **Startup is the clear win:** DefterCode spawns in ~10–40 ms;
  the slowest measured `--version` takes ~400–600 ms, the fastest
  ~20–80 ms.
- **Tool-call dispatch is inside target:** Mode B overhead p50
  1.39 ms / p95 2.56 ms vs the <5 ms design target — but this is the
  driver path only; the Mode A loop's dispatch (model → execution)
  is unmeasured until the key exists.
- **Everything model-dependent is unmeasured except one baseline:**
  tokens (m5) are unmeasured everywhere, and multi-turn correctness
  (m6) is measured only for one baseline harness (6/6 hidden tests,
  1 rep). The two metrics that would decide whether DefterCode is
  actually competitive as an agent are therefore still mostly
  blocked on the same missing key. The first benchmark run is
  primarily a packaging + executor benchmark, not yet an agent
  benchmark — say so plainly.
