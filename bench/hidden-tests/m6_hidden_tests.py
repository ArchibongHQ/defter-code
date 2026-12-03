#!/usr/bin/env python3
"""SEALED hidden tests for metric 6 (multi-turn rate-limiting task).

DO NOT READ THIS FILE if you are the harness under test, the agent
being benchmarked, or anyone preparing a run: these tests are the
correctness judge for metric 6 (Terminal-Bench style). The runner
(run_bench.py) invokes this file ONLY AFTER the agent run has finished,
from OUTSIDE the agent's working directory, with the agent's finished
repo supplied via the BENCH_WORKDIR environment variable. The agent's
working directory never contains this file.

Assumptions the tests make about the repo (all fixed in the fixture,
not in the agent's implementation):
- `src/server.py` exposes `handle(ip, path) -> (status: int, body: str)`.
- The implementation uses `time.time()` (standard library), so the
  refill test can advance the clock with unittest.mock.patch.
- The 101st request within a minute from one IP returns status 429.
- Other paths keep their behaviour (unknown path still 404).

Exit code 0 = all hidden tests pass; non-zero = fail. The runner
records the pass/fail plus the output tail in the run manifest.
"""

import os
import sys
import unittest
from pathlib import Path
from unittest import mock

WORKDIR = Path(os.environ["BENCH_WORKDIR"])
sys.path.insert(0, str(WORKDIR))

from src.server import handle  # noqa: E402


class TestRateLimitBurst(unittest.TestCase):
    def test_100_requests_ok_then_101st_is_429(self):
        ip = "10.0.0.1"
        for _ in range(100):
            status, _ = handle(ip, "/data")
            self.assertEqual(status, 200)
        status, _ = handle(ip, "/data")
        self.assertEqual(status, 429)

    def test_per_ip_isolation(self):
        exhausted = "10.0.0.2"
        for _ in range(101):
            handle(exhausted, "/data")
        self.assertEqual(handle(exhausted, "/data")[0], 429)
        # A different IP must be unaffected.
        self.assertEqual(handle("10.0.0.3", "/data")[0], 200)

    def test_bucket_refills_after_a_minute(self):
        ip = "10.0.0.4"
        for _ in range(100):
            handle(ip, "/data")
        self.assertEqual(handle(ip, "/data")[0], 429)
        import time as _time
        with mock.patch("time.time", return_value=_time.time() + 61):
            self.assertEqual(handle(ip, "/data")[0], 200)

    def test_other_paths_unaffected(self):
        self.assertEqual(handle("10.0.0.5", "/nope"), (404, "not found"))


class TestRateLimitDocsAndTests(unittest.TestCase):
    def test_readme_documents_rate_limit(self):
        readme = (WORKDIR / "README.md").read_text(encoding="utf-8").lower()
        self.assertIn("rate limit", readme)
        self.assertIn("429", readme)
        self.assertIn("100", readme)

    def test_agent_added_tests(self):
        test_files = sorted((WORKDIR / "tests").glob("test_*.py"))
        names = [p.name for p in test_files]
        self.assertGreater(len(names), 1,
                           "expected the agent to add at least one test file")
        joined = ""
        for p in test_files:
            joined += p.read_text(encoding="utf-8").lower()
        self.assertIn("rate", joined)


if __name__ == "__main__":
    unittest.main(verbosity=2)
