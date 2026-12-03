"""Passing tests for the working greeter (metric 3 fixture)."""

import unittest

from src.greeter import greet


class TestGreeter(unittest.TestCase):
    def test_greet(self):
        self.assertEqual(greet("bench"), "hello, bench")


if __name__ == "__main__":
    unittest.main()
