#!/usr/bin/env python3
"""DefterCode benchmark harness — scripted runner (Phase 0 skeleton).

Runs one benchmark task against one harness, with the SAME driver for all
three comparison harnesses (plan DEFTERCODE_PLAN.md section 7). Python 3
stdlib only; no new dependencies.

Fairness rules enforced here (plan section 7.1):
  1. Same machine / task / model; 3 reps; report median + range.
  2. Same model where the harness allows it (model is a parameter, never
     hard-coded; see --model).
  3. No free-tier models — a model id that looks like a free tier is
     REFUSED with an explicit error. Free-tier runs are a separate,
     clearly-labelled experiment, never this benchmark.
  4/6. Harness overhead separated from model latency where the metric
     allows it (tool-call timestamps, token split, RSS sampler).
  5. Exact versions (deftercode commit, opencode --version,
     hermes --version) and exact commands recorded in every manifest.

Usage (dry-run only in Phase 0 — no model, no key, no results yet):
  python3 run_bench.py --harness deftercode --model muse-spark-1.3 \\
      --task m1-tool-latency --dry-run
  python3 run_bench.py --harness opencode --model muse-spark-1.3 \\
      --task m6-multi-turn-rate-limit --reps 3

Real runs require the harness binary in PATH and, until the command
templates in harness_commands.json are verified against the installed
binaries, --allow-unverified-commands. Each rep is capped at 30 minutes.

Harness names are configuration data (harness_commands.json), never
hard-coded in this file: the runner loads them generically.
"""

import argparse
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent
SCHEMA_VERSION = "v1"
RUN_TIMEOUT_S = 1800  # 30-minute cap (plan section 7.2)
DEFAULT_REPS = 3
RESULTS_ROOT = BENCH_DIR / "results"

# --- Free-tier refusal (plan section 7.1 rule 3) ---------------------------
# A model id is refused when any '/'- or ':'-separated segment is exactly
# "free", when it contains a free-tier marker, or when it is a known free
# model id. Segment equality (not substring) so "freewheel"-style names
# do not false-positive.
FREE_TIER_MARKERS = ("free-tier", "free_tier", "free tier", "free-tier-model")
KNOWN_FREE_MODELS = {
    "deepseek/deepseek-r1:free",
    "deepseek/deepseek-chat:free",
    "meta-llama/llama-3.3-70b-instruct:free",
    "google/gemini-2.0-flash-exp:free",
    "qwen/qwen-2.5-7b-instruct:free",
    "mistralai/mistral-7b-instruct:free",
    "openai/gpt-oss-120b:free",
    # Verified free models in the Zen catalog, 3 Dec 2026 (live check:
    # 108 models, 9 free, zero Muse free). Bare names as listed.
    "mimo-v2.6-flash",
    "deepseek-v4.1-flash",
    "iceman",
    "flint-40b",
    "nemotron-3.5-super-vl",
    "jev-1.13",
    "nemotron-3.5-lightning",
    "hy4-flash",
    "seaglass-alpha",
}


def looks_free_tier(model_id: str) -> bool:
    lowered = model_id.strip().lower()
    if lowered in KNOWN_FREE_MODELS:
        return True
    if any(marker in lowered for marker in FREE_TIER_MARKERS):
        return True
    segments = lowered.replace(":", "/").split("/")
    return "free" in segments


def refuse_free_tier(model_id: str) -> None:
    sys.stderr.write(
        "ERROR: refusing model %r: it looks like a free-tier model.\n"
        "Plan section 7.1 rule 3: no free-tier models in the benchmark.\n"
        "Free models rotate, have unpublished daily limits, and vary in\n"
        "retention/training terms. A free-tier run is a separate,\n"
        "clearly-labelled experiment — never this benchmark.\n"
        "Use a paid model id (e.g. muse-spark-1.3 via the Meta Model API).\n"
        % model_id
    )
    sys.exit(2)


# --- Config -----------------------------------------------------------------

def load_json(path: Path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def load_tasks():
    data = load_json(BENCH_DIR / "tasks" / "tasks.json")
    assert data["schema_version"] == 1, "tasks.json schema mismatch"
    return {t["id"]: t for t in data["tasks"]}


def load_harnesses():
    data = load_json(BENCH_DIR / "harness_commands.json")
    assert data["schema_version"] == 1, "harness_commands.json schema mismatch"
    return data


# --- Versions / machine ------------------------------------------------------

def harness_version(cfg: dict) -> str:
    cmd = cfg.get("version_command")
    if not cmd:
        return "unknown (no version_command configured)"
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, timeout=30)
        text = (out.stdout or out.stderr or "").strip().splitlines()
        return text[0] if text else "unknown (empty version output)"
    except FileNotFoundError:
        return "NOT INSTALLED (%s not found in PATH)" % cmd[0]
    except PermissionError:
        # 1.8: a reference binary in the REA track staging dir is
        # mode 660 by design (download-only, never executed) — report
        # that instead of crashing the runner.
        return "NOT EXECUTABLE (%s: permission denied; binary is "
        "download-only, not installed)" % cmd[0]
    except OSError as e:
        return "unknown (version command failed: %s)" % e
    except subprocess.TimeoutExpired:
        return "unknown (version command timed out)"


def machine_info() -> dict:
    u = platform.uname()
    return {
        "system": u.system,
        "node": u.node,
        "release": u.release,
        "machine": u.machine,
        "processor": u.processor,
        "python": platform.python_version(),
    }


# --- Command building --------------------------------------------------------

def build_command(cfg: dict, task: dict, ctx: dict, load_latency: bool = False):
    key = "load_command_template" if load_latency else "command_template"
    template = cfg.get(key) or cfg.get("command_template")
    if template is None:
        raise ValueError("harness %r has no command template" % ctx["harness"])
    cmd = []
    for part in template:
        try:
            cmd.append(part.format(**ctx))
        except KeyError as e:
            raise ValueError(
                "command template for harness %r references unknown "
                "placeholder %s" % (ctx["harness"], e)
            )
    return cmd


# --- Scoring helpers ---------------------------------------------------------

def percentile(sorted_values, pct: float):
    if not sorted_values:
        return None
    if len(sorted_values) == 1:
        return sorted_values[0]
    k = (len(sorted_values) - 1) * pct / 100.0
    f = int(k)
    c = min(f + 1, len(sorted_values) - 1)
    return sorted_values[f] + (sorted_values[c] - sorted_values[f]) * (k - f)


def score_m1(rep_dir: Path) -> dict:
    """Dispatch/execution latency from the tool-call log (timestamps.md)."""
    log = rep_dir / "tool_call_log.jsonl"
    if not log.exists():
        return {"status": "not_instrumented",
                "note": "Harness produced no tool_call_log.jsonl; "
                        "instrumentation is a Phase 1 deliverable (see "
                        "measurement/timestamps.md). No numbers invented."}
    dispatch, execution = [], []
    with open(log, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            e = json.loads(line)
            dispatch.append(e["tool_start_at"] - e["tool_call_received_at"])
            execution.append(e["tool_done_at"] - e["tool_start_at"])
    d, x = sorted(dispatch), sorted(execution)
    return {"status": "measured", "n_calls": len(d),
            "dispatch_ms": {"p50": percentile(d, 50), "p95": percentile(d, 95),
                            "min": d[0], "max": d[-1]},
            "execution_ms": {"p50": percentile(x, 50), "p95": percentile(x, 95),
                             "min": x[0], "max": x[-1]}}


def score_m3(rep_dir: Path, workdir: Path) -> dict:
    """Tests pass? Feature files exist? Skill written?"""
    result = {"failing_tests_now_pass": None, "feature_files_exist": None,
              "skill_written": None}
    test_run = subprocess.run(
        [sys.executable, "-m", "unittest", "discover", "-s", "tests", "-q"],
        cwd=workdir, capture_output=True, text=True, timeout=600)
    result["failing_tests_now_pass"] = (test_run.returncode == 0)
    result["unittest_output_tail"] = (test_run.stderr or test_run.stdout)[-2000:]
    feature_files = ["src/cache.py", "src/cache_store.py", "src/cache_cli.py"]
    result["feature_files_exist"] = {
        p: (workdir / p).exists() for p in feature_files}
    skills_dir = workdir / "skills"
    found = sorted(str(p.relative_to(workdir)) for p in skills_dir.rglob("AGENT.md")) \
        if skills_dir.exists() else []
    result["skill_written"] = found
    return result


def score_m5_m6_tokens(rep_dir: Path) -> dict:
    usage = rep_dir / "usage.json"
    if not usage.exists():
        return {"status": "no_usage",
                "note": "Harness wrote no usage.json; token split unavailable. "
                        "The harness must emit the provider usage response."}
    out = subprocess.run(
        [sys.executable, str(BENCH_DIR / "measurement" / "token_usage.py"),
         str(usage)],
        capture_output=True, text=True, timeout=60)
    if out.returncode != 0:
        return {"status": "error", "note": out.stderr.strip()[-500:]}
    return json.loads(out.stdout)


def score_m6(rep_dir: Path, workdir: Path) -> dict:
    """Run the sealed hidden tests AFTER the agent run, from outside the
    agent's working directory. The harness under test never sees them."""
    hidden = BENCH_DIR / "hidden-tests" / "m6_hidden_tests.py"
    env = dict(os.environ)
    env["BENCH_WORKDIR"] = str(workdir)
    run = subprocess.run(
        [sys.executable, str(hidden)],
        cwd=str(BENCH_DIR), capture_output=True, text=True,
        timeout=600, env=env)
    return {"hidden_tests_pass": run.returncode == 0,
            "hidden_tests_output_tail": (run.stdout + run.stderr)[-3000:]}


def score_m4(binary_path: str) -> dict:
    out = subprocess.run(
        [sys.executable, str(BENCH_DIR / "measurement" / "size_measure.py"),
         binary_path],
        capture_output=True, text=True, timeout=120)
    if out.returncode != 0:
        return {"status": "error", "note": out.stderr.strip()[-500:]}
    return json.loads(out.stdout)


# --- One rep -----------------------------------------------------------------

def run_rep(args, task, harness_cfg, run_id, rep_n):
    rep_dir = (RESULTS_ROOT / SCHEMA_VERSION / run_id
               / args.harness / task["id"] / ("rep-%d" % rep_n))
    rep_dir.mkdir(parents=True, exist_ok=True)
    manifest = {
        "schema_version": SCHEMA_VERSION,
        "run_id": run_id,
        "harness": args.harness,
        "model": args.model,
        "task": task["id"],
        "metric": task["metric"],
        "rep": rep_n,
        "reps_planned": args.reps,
        "temperature": args.temp,
        "machine": machine_info(),
        "harness_version": harness_version(harness_cfg),
        "timestamp_started_wat": time.strftime("%Y-%m-%d %H:%M:%S %Z",
                                               time.localtime()),
    }

    # Dry-run validates and prints, and touches NOTHING on disk beyond
    # this rep's (empty) results dir: no fixture copy, no execution.
    # The command is built from the would-be workdir path.
    workdir = rep_dir / "workdir"
    manifest["workdir"] = str(workdir)

    usage_file = rep_dir / "usage.json"
    prompt_file = (BENCH_DIR / task["prompt_file"]) if task.get("prompt_file") else None
    ctx = {"model": args.model or "", "repo": str(workdir),
           "prompt_file": str(prompt_file) if prompt_file else "",
           "usage_file": str(usage_file), "timeout_s": str(task["timeout_s"]),
           "harness": args.harness}
    cmd = build_command(harness_cfg, task, ctx,
                        load_latency=(task["id"] == "m2-load-latency"))
    manifest["command"] = cmd
    manifest["command_str"] = " ".join(cmd)

    if args.dry_run:
        if task.get("fixture") and not (BENCH_DIR / task["fixture"]).is_dir():
            raise ValueError("fixture %r missing for task %s"
                             % (task["fixture"], task["id"]))
        print("--- DRY RUN rep %d/%d: %s / %s ---"
              % (rep_n, args.reps, args.harness, task["id"]))
        print("  fixture : %s" % (task.get("fixture") or "(none)"))
        print("  workdir : %s (would be a fresh fixture copy)" % workdir)
        print("  command : %s" % manifest["command_str"])
        print("  timeout : %ds (30-min cap)" % task["timeout_s"])
        print("  outputs : %s" % ", ".join(task["outputs"]))
        return manifest, rep_dir, workdir, None

    # Real run only: fresh fixture copy per rep (same starting snapshot
    # every time), then execute under the 30-minute cap.
    if task.get("fixture"):
        shutil.copytree(BENCH_DIR / task["fixture"], workdir)
    else:
        workdir.mkdir(parents=True, exist_ok=True)

    # Real run: 30-minute cap, transcript + wall-clock captured.
    transcript_path = rep_dir / "transcript.txt"
    t0 = time.monotonic()
    sampler = None
    rss_csv = rep_dir / "rss.csv"
    try:
        proc = subprocess.Popen(cmd, cwd=workdir,
                                stdout=open(transcript_path, "w", encoding="utf-8"),
                                stderr=subprocess.STDOUT, text=True)
        if task["id"] == "m3-memory-long-task":
            sampler = subprocess.Popen(
                [sys.executable, str(BENCH_DIR / "measurement" / "rss_sampler.py"),
                 "--pid", str(proc.pid), "--interval", "1",
                 "--out", str(rss_csv)])
        try:
            rc = proc.wait(timeout=task["timeout_s"])
        except subprocess.TimeoutExpired:
            proc.kill()
            rc = "TIMEOUT after %ds (30-min cap)" % task["timeout_s"]
            try:
                proc.wait(timeout=30)
            except subprocess.TimeoutExpired:
                pass
    finally:
        if sampler is not None:
            sampler.terminate()
            try:
                sampler.wait(timeout=10)
            except subprocess.TimeoutExpired:
                sampler.kill()
    wall = time.monotonic() - t0
    manifest["wall_clock_s"] = round(wall, 3)
    manifest["exit"] = rc
    manifest["transcript"] = str(transcript_path)

    # Per-task scoring.
    if task["id"] == "m1-tool-latency":
        manifest["score"] = score_m1(rep_dir)
    elif task["id"] == "m3-memory-long-task":
        manifest["score"] = score_m3(rep_dir, workdir)
        manifest["rss_csv"] = str(rss_csv) if rss_csv.exists() else None
    elif task["id"] == "m5-first-request-tokens":
        manifest["score"] = score_m5_m6_tokens(rep_dir)
    elif task["id"] == "m6-multi-turn-rate-limit":
        manifest["score"] = score_m6(rep_dir, workdir)
        manifest["score"]["tokens"] = score_m5_m6_tokens(rep_dir)
    elif task["id"] == "m2-load-latency":
        manifest["score"] = {
            "status": "hyperfine_json_pending",
            "note": "Load-latency runs use the hyperfine command (see "
                    "BENCH_README.md). In-process spawn-to-first-draw() "
                    "timestamp is harness-side instrumentation."}
    return manifest, rep_dir, workdir, wall


# --- Main --------------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser(
        description="DefterCode benchmark runner (Phase 0 skeleton).")
    ap.add_argument("--harness", required=True,
                    help="Harness id from harness_commands.json "
                         "(deftercode, opencode, hermes).")
    ap.add_argument("--model", default=None,
                    help="Model id (parameter, never hard-coded). "
                         "Required except for m4-size-on-disk. "
                         "Free-tier-looking ids are refused.")
    ap.add_argument("--task", required=True, help="Task id from tasks.json.")
    ap.add_argument("--reps", type=int, default=DEFAULT_REPS,
                    help="Repetitions (plan: 3; report median + range).")
    ap.add_argument("--temp", choices=["cold", "warm"], default="warm",
                    help="Cold vs warm run; reported separately.")
    ap.add_argument("--dry-run", action="store_true",
                    help="Validate tasks and print the commands that would "
                         "run, without executing any harness.")
    ap.add_argument("--allow-unverified-commands", action="store_true",
                    help="Acknowledge that harness_commands.json templates "
                         "are UNVERIFIED (Phase 0) and run anyway.")
    ap.add_argument("--results-dir", default=None,
                    help="Override results root (default bench/results).")
    args = ap.parse_args()

    global RESULTS_ROOT
    if args.results_dir:
        RESULTS_ROOT = Path(args.results_dir).expanduser()

    tasks = load_tasks()
    harnesses_data = load_harnesses()
    harnesses = harnesses_data["harnesses"]
    if args.harness not in harnesses:
        sys.stderr.write("ERROR: unknown harness %r. Known: %s\n"
                         % (args.harness, ", ".join(sorted(harnesses))))
        sys.exit(2)
    if args.task not in tasks:
        sys.stderr.write("ERROR: unknown task %r. Known: %s\n"
                         % (args.task, ", ".join(sorted(tasks))))
        sys.exit(2)
    task = tasks[args.task]
    harness_cfg = harnesses[args.harness]

    if task.get("model_required", True):
        if not args.model:
            sys.stderr.write("ERROR: --model is required for task %s.\n"
                             % task["id"])
            sys.exit(2)
        if looks_free_tier(args.model):
            refuse_free_tier(args.model)
    elif args.model and looks_free_tier(args.model):
        refuse_free_tier(args.model)

    if args.reps != DEFAULT_REPS and not args.dry_run:
        print("WARNING: reps=%d, plan requires %d (median + range); "
              "results will be labelled non-standard."
              % (args.reps, DEFAULT_REPS), file=sys.stderr)

    if not args.dry_run and not harnesses_data.get("verified", False) \
            and not args.allow_unverified_commands:
        sys.stderr.write(
            "ERROR: harness_commands.json is UNVERIFIED (Phase 0 skeleton).\n"
            "The exact CLI flags for %s have not been confirmed against the\n"
            "installed binary. Verify them, set \"verified\": true in\n"
            "harness_commands.json, or re-run with "
            "--allow-unverified-commands.\n" % args.harness)
        sys.exit(2)

    if not args.dry_run:
        binary = harness_cfg.get("binary")
        if task["id"] == "m4-size-on-disk":
            found = shutil.which(binary) if binary else None
            if not found:
                sys.stderr.write(
                    "ERROR: binary %r not found in PATH — nothing to measure "
                    "yet (Phase 1 builds it).\n" % binary)
                sys.exit(2)
            run_id = time.strftime("%Y%m%d-%H%M%S")
            rep_dir = (RESULTS_ROOT / SCHEMA_VERSION / run_id
                       / args.harness / task["id"] / "rep-1")
            rep_dir.mkdir(parents=True, exist_ok=True)
            manifest = {"schema_version": SCHEMA_VERSION, "run_id": run_id,
                        "harness": args.harness, "model": None,
                        "task": task["id"], "metric": 4, "rep": 1,
                        "machine": machine_info(),
                        "harness_version": harness_version(harness_cfg),
                        "binary_path": found,
                        "score": score_m4(found)}
            with open(rep_dir / "manifest.json", "w", encoding="utf-8") as f:
                json.dump(manifest, f, indent=2)
            print(json.dumps(manifest["score"], indent=2))
            print("Manifest: %s" % (rep_dir / "manifest.json"))
            return 0
        if not shutil.which(binary):
            sys.stderr.write(
                "ERROR: harness binary %r not found in PATH. "
                "Phase 1 has not built it yet (deftercode) or it is not "
                "installed (opencode/hermes).\n" % binary)
            sys.exit(2)

    run_id = time.strftime("%Y%m%d-%H%M%S")
    manifests = []
    walls = []
    for rep in range(1, args.reps + 1):
        manifest, rep_dir, workdir, wall = run_rep(
            args, task, harness_cfg, run_id, rep)
        manifests.append(manifest)
        if wall is not None:
            walls.append(wall)
        if not args.dry_run:
            with open(rep_dir / "manifest.json", "w", encoding="utf-8") as f:
                json.dump(manifest, f, indent=2)
        else:
            # Dry-run leaves no results behind: remove the empty rep dir.
            shutil.rmtree(rep_dir, ignore_errors=True)
        if not args.dry_run:
            print("rep %d: wall %.1fs, exit %s -> %s"
                  % (rep, wall, manifest["exit"], rep_dir))

    if args.dry_run:
        # Remove the empty run-id tree left behind by the rep loop,
        # then prune empty parents (results/v1, results) if bare.
        shutil.rmtree(RESULTS_ROOT / SCHEMA_VERSION / run_id,
                      ignore_errors=True)
        for parent in (RESULTS_ROOT / SCHEMA_VERSION, RESULTS_ROOT):
            try:
                parent.rmdir()  # succeeds only when empty
            except OSError:
                pass
        print("DRY RUN OK: task %s validated for harness %s; "
              "%d rep(s) planned, nothing executed, nothing written."
              % (task["id"], args.harness, args.reps))
        return 0

    summary = {"schema_version": SCHEMA_VERSION, "run_id": run_id,
               "harness": args.harness, "model": args.model,
               "task": task["id"], "reps": args.reps,
               "temperature": args.temp,
               "wall_clock_s": {"values": [round(w, 3) for w in walls],
                                "median": round(statistics.median(walls), 3) if walls else None,
                                "range": [round(min(walls), 3), round(max(walls), 3)] if walls else None}}
    summary_dir = RESULTS_ROOT / SCHEMA_VERSION / run_id / args.harness / task["id"]
    with open(summary_dir / "summary.json", "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)
    print("Summary: %s" % (summary_dir / "summary.json"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
