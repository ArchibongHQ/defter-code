# Benchmark harness — Phase 0 skeleton (slice 0.5)

DefterCode vs OpenCode vs Hermes Agent, six metrics (plan
`DEFTERCODE_PLAN.md` §7). Scripted runner + fixed tasks + measurement
code, runnable later — **not run now**.

## What is ready

- **Runner** — `run_bench.py` (Python 3 stdlib only, no new
  dependencies). One driver for all three harnesses:
  `--harness {deftercode,opencode,hermes} --model <model-id>
  --task <task-id> --reps 3`, 30-minute cap per rep, transcript +
  token usage + tool-call log + wall-clock captured, results written
  to versioned `results/v1/<run-id>/<harness>/<task>/rep-N/` with a
  `manifest.json` (versions, machine, exact command) and a
  `summary.json` (median + range over reps).
- **Fairness rules as executable checks** — same machine/task/model;
  3 reps; cold vs warm reported separately (`--temp cold|warm`); the
  runner REFUSES a model id that looks like a free tier (plan §7.1
  rule 3, explicit error, exit 2); versions recorded
  (`defter --version`, `opencode --version`, `hermes --version`, plus
  DefterCode commit when the repo exists); exact commands logged in
  every manifest for reproducibility.
- **Fixed tasks** — `tasks/tasks.json` + prompt files for all six
  metrics (§7.2): m1 fixed 20-call script (`m1_tool_calls.json`),
  m2 load-to-first-frame, m3 30-min long task, m4 size on disk,
  m5 fixed first request on an empty repo, m6 multi-turn
  rate-limiting task.
- **Fixed fixtures** — `fixtures/`: `m1-repo` (10,240-byte file,
  `FIXME` search targets, git repo for `git status`), `m3-repo`
  (3-file cache feature spec + 2 failing tests + empty `skills/`),
  `m5-empty-repo` (README only), `m6-repo` (tiny service with the
  stable `handle(ip, path)` interface the hidden tests call).
- **Hidden tests (sealed)** — `hidden-tests/m6_hidden_tests.py`:
  burst limit (100 OK, 101st 429), per-IP isolation, refill after a
  minute, other paths unaffected, README documents the limit, agent
  added tests. Run by the runner AFTER the agent run, from outside
  the agent's working directory; the harness under test never sees
  them. See `hidden-tests/README_SEALED.md`.
- **Measurement code** — `measurement/`:
  - `timestamps.md` — tool-call instrumentation spec
    (`tool_call_received_at` → `tool_start_at` → `tool_done_at`,
    JSONL schema, dispatch vs execution latency, first-frame log).
  - `rss_sampler.py` — 1 s `ps`-based RSS sampler for the harness
    process tree only (model server excluded by design), CSV output.
  - `token_usage.py` — reads the provider usage response, splits
    system / skill-index / tool-definitions / user / output, computes
    the harness "tax" (system + tool definitions). Never estimates.
  - `size_measure.py` — `du`/`ls` size measurement, binary-only and
    total-installed separately, DefterCode ≤15 MB target flag.
- **Comparison targets** — `COMPARISON_TARGETS.md`: OpenCode v2.4.4
  (installed at `~/workspace/tools/opencode/opencode`, 255 MB) and
  Hermes v0.23.6 (source-only), recorded as data, not code.

## What is NOT run yet

- **No model, no key, no results.** There is no API key for the
  benchmark model, and none is created, bought, or entered here.
  The benchmark model (`muse-spark-1.3` recommended, plan §9.2
  decision 2) is undecided pending Peter's decision 1 (standalone
  provider key). The harness takes `--model` as a parameter and
  never hard-codes a key or a free-tier model.
- **No harness binary exists yet for DefterCode** (built in Phase 1).
  OpenCode v2.4.4 is installed; Hermes v0.23.6 is source-only and
  its invocation on this box is unconfirmed.
- **Command templates UNVERIFIED** — `harness_commands.json` has
  `"verified": false`. The exact CLI flags for each harness
  (especially the headless `run` invocation and prompt-file flag)
  must be confirmed against the installed binaries at the first real
  run. The runner refuses a real run without
  `--allow-unverified-commands` until then.
- **Harness-side instrumentation is a Phase 1 deliverable** —
  `tool_call_log.jsonl`, `usage.json` (with the per-section token
  split), and `first_frame.json` are produced by the harness, not
  by this runner. Until a harness emits them, the runner reports
  "not instrumented" / "no usage" instead of inventing numbers.
- **Metric 2 (load latency)** uses hyperfine for the headless
  one-shot path; `hyperfine` must be installed before the first
  real m2 run, and the TUI first-frame path needs the in-process
  timestamp from the harness.

## Dry-run testing done (Phase 0, no model, no execution)

- `run_bench.py --dry-run` validated for all 6 tasks × all 3
  harnesses (18 combinations): tasks validate, fixtures resolve,
  commands print, nothing executes.
- Free-tier refusal tested: `--model deepseek/deepseek-r1:free`
  exits 2 with the §7.1 rule 3 error; `--model mimo-v2.6-flash`
  (verified free, 3 Dec 2026) likewise.
- Missing `--model` rejected for model tasks; m4 accepts no model.
- All Python files compile (`py_compile`); `tasks.json` and
  `harness_commands.json` parse; `m1_tool_calls.json` lists exactly
  20 calls; `src/data_10k.txt` is exactly 10,240 bytes.
- Fixture sanity: m3's 2 tests fail on the shipped fixture and a
  reference implementation (written in /tmp, not in the fixture)
  makes them pass; m6 baseline tests pass on the shipped fixture
  and the sealed hidden tests pass against a reference
  rate-limiting implementation (also in /tmp) and fail on the
  unmodified fixture — so the hidden-test set discriminates.

## First benchmark run (Phase 1 deliverable)

Prerequisites: DefterCode built (Phase 1), a paid model key supplied
by Peter through the Secure Vault flow (decision 1), command
templates verified against the installed binaries, `hyperfine`
installed for metric 2.

```bash
cd ~/workspace/scratch/deftercode-phase0-2026-12-03/slice-0.5-bench/bench

# 1. Verify the command templates, then set "verified": true in
#    harness_commands.json (or pass --allow-unverified-commands).
# 2. One task, one harness, dry-run first:
python3 run_bench.py --harness deftercode --model muse-spark-1.3 \
    --task m5-first-request-tokens --dry-run

# 3. Full first run — all six metrics, all three harnesses, 3 reps:
for task in m1-tool-latency m2-load-latency m3-memory-long-task \
            m4-size-on-disk m5-first-request-tokens m6-multi-turn-rate-limit; do
  for harness in deftercode opencode hermes; do
    python3 run_bench.py --harness $harness --model muse-spark-1.3 \
        --task $task --reps 3
  done
done

# 4. Results land in results/v1/<run-id>/<harness>/<task>/rep-N/
#    (manifest.json per rep, summary.json per task).
```

Cold vs warm: run each metric once with `--temp cold` (caches
cleared where permitted) and once with `--temp warm`, and report
them separately — never blended.
