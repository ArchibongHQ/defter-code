#!/usr/bin/env python3
"""RSS sampler for metric 3 (memory during a long task).

Samples the RSS of a process tree every N seconds (default 1 s) using
`ps` (stdlib only, no new dependencies) and writes CSV:
    timestamp_iso,elapsed_s,total_rss_kb,process_count,peak_rss_kb

total_rss_kb is the sum of RSS over the target PID and all of its
descendants at that instant. The model server / child processes are
EXCLUDED by design: the sampler only follows the harness process tree
rooted at --pid, so a harness that shells out to a model server does
not get the server's memory counted against it (plan section 7.2,
metric 3). If a harness spawns the model in-process, that is the
harness's own memory and is correctly included.

Usage:
  python3 rss_sampler.py --pid 1234 --interval 1 --out rss.csv
The sampler exits on its own when the target PID disappears, or when
it receives SIGTERM (the runner terminates it at the end of the run).
"""

import argparse
import csv
import subprocess
import sys
import time
from datetime import datetime, timezone


def process_tree_rss(root_pid: int):
    """Return (total_rss_kb, process_count) for root_pid + descendants."""
    out = subprocess.run(
        ["ps", "-eo", "pid,ppid,rss", "--no-headers"],
        capture_output=True, text=True, timeout=10)
    if out.returncode != 0:
        return None, 0
    children = {}
    rss = {}
    for line in out.stdout.splitlines():
        parts = line.split()
        if len(parts) != 3:
            continue
        pid, ppid, kb = int(parts[0]), int(parts[1]), int(parts[2])
        rss[pid] = kb
        children.setdefault(ppid, []).append(pid)
    if root_pid not in rss:
        return None, 0
    total, count = 0, 0
    stack = [root_pid]
    seen = set()
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        total += rss.get(pid, 0)
        count += 1
        stack.extend(children.get(pid, []))
    return total, count


def main():
    ap = argparse.ArgumentParser(description="RSS sampler (metric 3).")
    ap.add_argument("--pid", type=int, required=True)
    ap.add_argument("--interval", type=float, default=1.0)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    peak = 0
    t0 = time.monotonic()
    with open(args.out, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["timestamp_iso", "elapsed_s", "total_rss_kb",
                    "process_count", "peak_rss_kb"])
        while True:
            total, count = process_tree_rss(args.pid)
            if total is None:
                break  # target process is gone; sampling ends
            peak = max(peak, total)
            w.writerow([datetime.now(timezone.utc).isoformat(),
                        round(time.monotonic() - t0, 3), total, count, peak])
            f.flush()
            time.sleep(args.interval)
    print("rss sampler done: peak %d KB over %s" % (peak, args.out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
