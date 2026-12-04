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

## Rate limiting

`GET /data` is rate-limited with a token bucket: **at most 100
requests per minute per IP address**. The bucket starts full (100
tokens) and refills at 100 tokens per 60 seconds. The **101st
request within a minute from the same IP is rejected with HTTP
status 429** and body `"rate limited"`. Each IP has its own bucket —
one IP's usage never affects another IP. After a minute has passed
the bucket refills and the IP can make requests again. Other paths
are not rate-limited.
