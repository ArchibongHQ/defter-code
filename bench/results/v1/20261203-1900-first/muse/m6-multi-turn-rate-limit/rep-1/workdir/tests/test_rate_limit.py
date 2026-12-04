"""Tests for the /data rate limit (token bucket, 100/min/IP)."""

import unittest
from unittest import mock

from src.server import handle


class TestRateLimit(unittest.TestCase):
    def test_burst_100_ok_then_429(self):
        ip = "10.0.0.1"
        for _ in range(100):
            self.assertEqual(handle(ip, "/data"), (200, "ok"))
        self.assertEqual(handle(ip, "/data"), (429, "rate limited"))

    def test_other_ip_unaffected(self):
        for _ in range(100):
            self.assertEqual(handle("10.0.0.2", "/data"), (200, "ok"))
        self.assertEqual(handle("10.0.0.2", "/data"), (429, "rate limited"))
        # A different IP still has its full bucket.
        self.assertEqual(handle("10.0.0.3", "/data"), (200, "ok"))

    def test_bucket_refills_after_a_minute(self):
        import time as _time

        ip = "10.0.0.4"
        for _ in range(100):
            handle(ip, "/data")
        self.assertEqual(handle(ip, "/data")[0], 429)
        # Advance the mocked clock 61 seconds past the last real
        # request: the bucket refills.
        t0 = _time.time()
        now = [t0]

        def fake_time():
            return now[0]

        with mock.patch("time.time", fake_time):
            now[0] = t0 + 61.0
            self.assertEqual(handle(ip, "/data"), (200, "ok"))

    def test_other_paths_not_limited(self):
        ip = "10.0.0.5"
        for _ in range(150):
            self.assertEqual(handle(ip, "/nope"), (404, "not found"))
        self.assertEqual(handle(ip, "/data"), (200, "ok"))


if __name__ == "__main__":
    unittest.main()
