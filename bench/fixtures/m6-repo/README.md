# m6-repo — rate-limiting repo for metric 6 (multi-turn, hidden tests)

A tiny service with one endpoint. The benchmark task is to add
rate-limiting to the data endpoint (token bucket, 100/min/IP), add
tests, and update this README.

## Endpoints

- `GET /data` — returns status 200 and body `"ok"`. Handled by
  `handle(ip, path)` in `src/server.py`.
- Any other path — returns status 404 and body `"not found"`.

## Interface (stable — do not change it)

`src/server.py` exposes `handle(ip, path) -> (status: int, body: str)`.
`ip` is the caller's IP address as a string; `path` is the request path.
The hidden tests for metric 6 call this function directly.

## Rate limiting (to be added)

See `tasks/m6_prompt.md`. The hidden tests check: 100 requests per
minute per IP, the 101st within a minute returns 429, a different IP
is unaffected, and the bucket refills after a minute.
