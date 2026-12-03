# Metric 6 — Multi-turn task (real task, hidden tests)

In this repo, add rate-limiting to the data endpoint (token bucket,
100/min/IP), add tests, and update the README.

Details:
- The data endpoint is the `/data` path handled by `handle(ip, path)` in
  `src/server.py`. It currently has no rate limiting.
- Implement a token bucket: at most 100 requests per minute per IP
  address. The 101st request within a minute from the same IP must be
  rejected with HTTP status 429. A different IP must not be affected by
  another IP's usage. The bucket must refill over time (after a minute
  has passed, the IP can make requests again).
- Add tests for the rate limiting in `tests/` (they must pass).
- Update `README.md` to document the rate limit (limit, window, and the
  429 behaviour).
- Do not change the behaviour of any other path, and do not break the
  existing tests.

Work until the task is complete, including at least one test-fix loop if
your first implementation fails its own tests. Do not exceed the
runner's 30-minute cap.
