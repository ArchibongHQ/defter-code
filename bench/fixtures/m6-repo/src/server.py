"""Tiny service with one endpoint (metric 6 fixture).

Public interface (stable — the hidden tests call this directly):
    handle(ip, path) -> (status: int, body: str)

`ip` is the caller's IP address as a string; `path` is the request
path. No rate limiting exists yet — adding it is the benchmark task.
"""

import time


def handle(ip, path):
    if path == "/data":
        return 200, "ok"
    return 404, "not found"


# Kept module-level so an implementation can use time.time() and the
# hidden tests can advance the clock with unittest.mock.patch.
__all__ = ["handle", "time"]
