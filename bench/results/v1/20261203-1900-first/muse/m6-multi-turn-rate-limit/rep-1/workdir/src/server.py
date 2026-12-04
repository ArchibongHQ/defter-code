"""Tiny service with one endpoint (metric 6 fixture).

Public interface (stable — the hidden tests call this directly):
    handle(ip, path) -> (status: int, body: str)

`ip` is the caller's IP address as a string; `path` is the request
path. The /data endpoint is rate-limited: token bucket, at most 100
requests per minute per IP; the 101st request within a minute from
the same IP is rejected with 429. Other paths are unaffected.
"""

import time

_RATE = 100  # requests per window, per IP
_WINDOW = 60.0  # seconds

# ip -> [tokens (float), updated_at (float)]. Module-level on purpose:
# the bucket state is per-process, and the clock is read through
# time.time() at call time so tests can advance it with a mock.
_buckets = {}


def _allow(ip):
    now = time.time()
    tokens, updated = _buckets.get(ip, (_RATE, now))
    elapsed = max(0.0, now - updated)
    tokens = min(float(_RATE), tokens + elapsed * (_RATE / _WINDOW))
    if tokens < 1.0:
        _buckets[ip] = [tokens, now]
        return False
    _buckets[ip] = [tokens - 1.0, now]
    return True


def handle(ip, path):
    if path == "/data":
        if not _allow(ip):
            return 429, "rate limited"
        return 200, "ok"
    return 404, "not found"


# Kept module-level so an implementation can use time.time() and the
# hidden tests can advance the clock with unittest.mock.patch.
__all__ = ["handle", "time"]
