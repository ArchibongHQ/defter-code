"""Baseline tests for the un-limited endpoint (metric 6 fixture)."""

import unittest

from src.server import handle


class TestServerBaseline(unittest.TestCase):
    def test_data_returns_ok(self):
        self.assertEqual(handle("1.2.3.4", "/data"), (200, "ok"))

    def test_unknown_path_returns_404(self):
        self.assertEqual(handle("1.2.3.4", "/nope"), (404, "not found"))


if __name__ == "__main__":
    unittest.main()
