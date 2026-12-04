#!/usr/bin/env python3
"""Metric 1 (tool-call latency) for DefterCode Mode B, measured through
the agent-driver (plan section 7.2, metric 1; plan section 4.2/4.3).

The model is NOT in this loop: Muse Spark (this runtime) is the thinker and
the driver is only the executor, so "time from the model emitting a
complete tool call to execution starting" is measured here as the
driver-side dispatch path — JSON-RPC request received, policy decided,
tool dispatched — with the model excluded by construction.

Per call the script records:
  - roundtrip_ms: client wall-clock from sending `tools/call` to
    receiving the full response (transport + dispatch + execution).
  - server_duration_ms: the `duration_ms` the driver reports inside
    the ToolResult (execution inside the registry only).
  - overhead_ms = roundtrip_ms - server_duration_ms: JSON-RPC parse +
    policy decision + ledger write + transport. This is the dispatch
    overhead analogue for Mode B (plan metric 1's "dispatch latency").

Runs the fixed 20-call script from tasks/m1_tool_calls.json against a
fresh copy of fixtures/m1-repo (same calls, same order, every rep),
3 reps by default, median + range. Writes a tool_call_log.jsonl in the
timestamps.md schema (tool_call_received_at / tool_start_at /
tool_done_at are client-side ms timestamps; the split is derived as
above, and the derivation is recorded in the log header line so the
runner's score_m1 — which expects in-process timestamps — is NOT run
on this file; scoring is done here, honestly, from the two clocks).

Usage:
  python3 driver_m1.py --binary target/release/defter-driver \
      --reps 3 --out bench/results/v1/<run-id>/deftercode/m1-tool-latency/

Requires the built defter-driver binary. No LLM, no key, no network.
"""

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent.parent
REPO = BENCH_DIR.parent


def percentile(sorted_values, pct):
    if not sorted_values:
        return None
    if len(sorted_values) == 1:
        return sorted_values[0]
    k = (len(sorted_values) - 1) * pct / 100.0
    f = int(k)
    c = min(f + 1, len(sorted_values) - 1)
    return sorted_values[f] + (sorted_values[c] - sorted_values[f]) * (k - f)


def summarise(values):
    s = sorted(values)
    return {"n": len(s),
            "p50": round(percentile(s, 50), 3) if s else None,
            "p95": round(percentile(s, 95), 3) if s else None,
            "min": round(s[0], 3) if s else None,
            "max": round(s[-1], 3) if s else None,
            "median": round(statistics.median(s), 3) if s else None,
            "range": [round(s[0], 3), round(s[-1], 3)] if s else None}


class Driver:
    """Minimal stdio NDJSON JSON-RPC client (same shape as
    scripts/driver-smoke-test.py)."""

    def __init__(self, binary, project_root, data_dir, skills_dir):
        env = {"PATH": os.environ["PATH"],
               "HOME": str(Path(tempfile.mkdtemp(prefix="defter-m1-home-"))),
               "RUSTUP_HOME": os.environ.get(
                   "RUSTUP_HOME", str(Path.home() / ".rustup")),
               "CARGO_HOME": os.environ.get(
                   "CARGO_HOME", str(Path.home() / ".cargo"))}
        self.proc = subprocess.Popen(
            [str(binary), "--project-root", str(project_root),
             "--data-dir", str(data_dir),
             "--skills-dir", str(skills_dir)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, env=env)
        self.next_id = 1

    def send(self, obj):
        self.proc.stdin.write(json.dumps(obj) + "\n")
        self.proc.stdin.flush()

    def recv(self):
        line = self.proc.stdout.readline()
        if not line:
            raise RuntimeError("driver closed stdout; stderr:\n"
                               + self.proc.stderr.read())
        return json.loads(line)

    def initialize(self):
        self.send({"jsonrpc": "2.0", "id": self.next_id,
                   "method": "initialize",
                   "params": {"protocol_version": "1.0",
                              "client_name": "bench-driver-m1",
                              "client_version": "1.0"}})
        self.next_id += 1
        out = self.recv()
        assert "error" not in out, out
        return out

    def call(self, name, arguments, approved=False):
        call_id = self.next_id
        self.next_id += 1
        params = {"name": name, "arguments": arguments}
        if approved:
            params["approved"] = True
        t_send = time.monotonic()
        self.send({"jsonrpc": "2.0", "id": call_id,
                   "method": "tools/call", "params": params})
        out = self.recv()
        t_recv = time.monotonic()
        assert "error" not in out, out
        result = out["result"]
        assert result["isError"] is False, result
        server_ms = result.get("duration_ms")
        return {"roundtrip_ms": (t_recv - t_send) * 1000.0,
                "server_duration_ms": server_ms,
                "overhead_ms": ((t_recv - t_send) * 1000.0 - server_ms
                                if server_ms is not None else None)}

    def shutdown(self):
        self.send({"jsonrpc": "2.0", "id": self.next_id,
                   "method": "shutdown", "params": {}})
        self.next_id += 1
        out = self.recv()
        self.proc.stdin.close()
        self.proc.wait(timeout=30)
        return out


def one_rep(binary, calls, rep_n, out_dir):
    tmp = Path(tempfile.mkdtemp(prefix="defter-m1-rep%d-" % rep_n))
    workdir = tmp / "workdir"
    shutil.copytree(BENCH_DIR / "fixtures" / "m1-repo", workdir)
    # 1.8 FIXTURE GAP: the Phase 0 fixture claims to be "a git repo for
    # `git status`" (BENCH_README.md) but ships no .git directory, so
    # the scripted `git status` calls fail with exit 128. Initialise a
    # repo in the per-rep COPY only (the fixture itself is untouched);
    # `git status` works on the unborn branch with files present.
    subprocess.run(["git", "init", "-q", str(workdir)], check=True,
                   timeout=60)
    data = tmp / "data"
    data.mkdir()
    driver = Driver(binary, workdir, data, REPO / "seed" / "skills")
    rows = []
    try:
        driver.initialize()
        for spec in calls:
            kind = spec["kind"]
            args = dict(spec["args"])
            if kind == "read":
                name, arguments = "read", {"path": args["path"]}
            elif kind == "search":
                name, arguments = "search", {"path": args["path"],
                                             "pattern": args["pattern"]}
            elif kind == "bash":
                name, arguments = "bash", {"command": args["command"]}
            else:
                raise ValueError("unknown m1 call kind %r" % kind)
            t0_ms = time.time() * 1000.0
            m = driver.call(name, arguments)
            t1_ms = time.time() * 1000.0
            rows.append({"n": spec["n"], "kind": kind,
                         "tool_call_received_at": t0_ms,
                         "tool_start_at": t0_ms + (m["overhead_ms"] or 0.0),
                         "tool_done_at": t1_ms,
                         "roundtrip_ms": round(m["roundtrip_ms"], 3),
                         "server_duration_ms": m["server_duration_ms"],
                         "overhead_ms": (round(m["overhead_ms"], 3)
                                        if m["overhead_ms"] is not None
                                        else None)})
        driver.shutdown()
    finally:
        if driver.proc.poll() is None:
            driver.proc.kill()
        shutil.rmtree(tmp, ignore_errors=True)
    log_path = out_dir / ("rep-%d-tool_call_log.jsonl" % rep_n)
    with open(log_path, "w", encoding="utf-8") as f:
        f.write(json.dumps({
            "note": "Mode B driver measurement. tool_call_received_at / "
                    "tool_done_at are client-side wall-clock ms; "
                    "tool_start_at is derived (received + overhead), "
                    "where overhead = roundtrip - server duration_ms. "
                    "Dispatch analogue = overhead_ms; execution = "
                    "server_duration_ms. No model in the loop."}) + "\n")
        for r in rows:
            f.write(json.dumps(r) + "\n")
    return rows


def main():
    ap = argparse.ArgumentParser(description="Metric 1 via defter-driver "
                                 "(Mode B).")
    ap.add_argument("--binary", required=True,
                    help="defter-driver binary (release build).")
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--out", required=True,
                    help="Output dir for per-rep logs + summary.json.")
    args = ap.parse_args()
    binary = Path(args.binary).resolve()
    if not binary.is_file():
        sys.stderr.write("ERROR: binary not found: %s\n" % binary)
        return 2
    calls = json.loads((BENCH_DIR / "tasks" / "m1_tool_calls.json")
                       .read_text())["calls"]
    assert len(calls) == 20, "m1 script must be exactly 20 calls"
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    all_rows = []
    rep_summaries = []
    for rep in range(1, args.reps + 1):
        rows = one_rep(binary, calls, rep, out_dir)
        all_rows.extend(rows)
        rep_summaries.append({
            "rep": rep,
            "roundtrip_ms": summarise([r["roundtrip_ms"] for r in rows]),
            "server_duration_ms": summarise(
                [r["server_duration_ms"] for r in rows]),
            "overhead_ms": summarise(
                [r["overhead_ms"] for r in rows if r["overhead_ms"] is not None]),
        })
        print("rep %d: %d calls, roundtrip median %.3f ms, "
              "server median %.3f ms, overhead median %.3f ms"
              % (rep, len(rows),
                 rep_summaries[-1]["roundtrip_ms"]["median"],
                 rep_summaries[-1]["server_duration_ms"]["median"],
                 rep_summaries[-1]["overhead_ms"]["median"]))
    summary = {
        "harness": "deftercode",
        "mode": "B (agent-driver; no model in the loop, zero LLM tokens)",
        "metric": 1,
        "task": "m1-tool-latency (fixed 20-call script, same order)",
        "binary": str(binary),
        "reps": args.reps,
        "per_rep": rep_summaries,
        "all_calls": {
            "roundtrip_ms": summarise([r["roundtrip_ms"] for r in all_rows]),
            "server_duration_ms": summarise(
                [r["server_duration_ms"] for r in all_rows]),
            "overhead_ms": summarise(
                [r["overhead_ms"] for r in all_rows
                 if r["overhead_ms"] is not None]),
        },
        "by_kind": {
            kind: {
                "roundtrip_ms": summarise(
                    [r["roundtrip_ms"] for r in all_rows
                     if r["kind"] == kind]),
                "server_duration_ms": summarise(
                    [r["server_duration_ms"] for r in all_rows
                     if r["kind"] == kind]),
            } for kind in ("read", "search", "bash")},
    }
    with open(out_dir / "summary.json", "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)
    print(json.dumps(summary["all_calls"], indent=2))
    print("Summary: %s" % (out_dir / "summary.json"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
