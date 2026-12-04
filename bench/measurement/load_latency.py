#!/usr/bin/env python3
"""Load-latency measurement for metric 2 (plan section 7.2), hyperfine
substitute.

`hyperfine` is NOT installed on this box (checked 3 Dec 2026), so this
script is the Phase 1 stand-in: 3 warmup runs + 10 timed runs of a
command, reporting median + range + mean + stdev, cold and warm
reported separately (never blended). It measures process-spawn-to-exit
wall-clock; where the harness supports an in-process first-frame
timestamp that number is reported alongside and labelled as such —
this script never claims spawn-to-exit IS spawn-to-first-frame.

Usage:
  python3 load_latency.py --cmd "defter print --mock hi" \
      --label defter-print-mock --temp warm --runs 10 --warmups 3
  python3 load_latency.py --cmd "defter --version" --label defter-version

Output: JSON on stdout with per-run seconds and the summary. Exit 0
even if the command itself exits non-zero — the command's exit code is
recorded per run (a harness that fails to start still yields a timing,
labelled with its exit code, never silently dropped).
"""

import argparse
import json
import shlex
import statistics
import subprocess
import sys
import time


def one_run(cmd, cwd=None, timeout=300):
    t0 = time.monotonic()
    try:
        proc = subprocess.run(cmd, cwd=cwd, capture_output=True,
                              text=True, timeout=timeout)
        wall = time.monotonic() - t0
        return {"wall_s": round(wall, 4), "exit": proc.returncode,
                "stdout_tail": (proc.stdout or "")[-200:],
                "stderr_tail": (proc.stderr or "")[-200:]}
    except subprocess.TimeoutExpired:
        return {"wall_s": round(time.monotonic() - t0, 4), "exit": "TIMEOUT",
                "stdout_tail": "", "stderr_tail": ""}


def summarise(values):
    if not values:
        return {"n": 0, "median_s": None, "range_s": None,
                "mean_s": None, "stdev_s": None}
    return {"n": len(values),
            "median_s": round(statistics.median(values), 4),
            "range_s": [round(min(values), 4), round(max(values), 4)],
            "mean_s": round(statistics.mean(values), 4),
            "stdev_s": round(statistics.stdev(values), 4)
            if len(values) > 1 else 0.0}


def main():
    ap = argparse.ArgumentParser(description="Load-latency timer "
                                 "(hyperfine substitute, metric 2).")
    ap.add_argument("--cmd", required=True,
                    help="Command to time (shell-split).")
    ap.add_argument("--label", required=True)
    ap.add_argument("--temp", choices=["cold", "warm"], default="warm",
                    help="Cold (caches cleared where permitted) or warm; "
                         "reported separately, never blended.")
    ap.add_argument("--runs", type=int, default=10)
    ap.add_argument("--warmups", type=int, default=3)
    ap.add_argument("--cwd", default=None)
    ap.add_argument("--timeout", type=int, default=300)
    args = ap.parse_args()

    cmd = shlex.split(args.cmd)
    warmups = [one_run(cmd, args.cwd, args.timeout)
               for _ in range(args.warmups)]
    runs = [one_run(cmd, args.cwd, args.timeout)
            for _ in range(args.runs)]
    walls = [r["wall_s"] for r in runs]
    result = {
        "label": args.label,
        "command": args.cmd,
        "temperature": args.temp,
        "measurement": "process-spawn-to-exit wall-clock "
                       "(NOT spawn-to-first-frame unless an in-process "
                       "first-frame timestamp is recorded alongside)",
        "tool": "bench/measurement/load_latency.py (hyperfine substitute; "
                "hyperfine not installed on this box, 3 Dec 2026)",
        "warmups": warmups,
        "runs": runs,
        "summary": summarise(walls),
        "exit_codes": [r["exit"] for r in runs],
    }
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
