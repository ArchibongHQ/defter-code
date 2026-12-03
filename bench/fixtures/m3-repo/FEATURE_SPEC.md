# Feature spec — in-memory cache (metric 3 long task)

Implement a small in-memory cache across exactly three new files.
Do not change the tests; the tests define the expected behaviour.

## `src/cache.py` — the cache itself

- `class Cache:` with methods:
  - `set(key, value)` — store a value under a string key.
  - `get(key)` — return the stored value, or `None` if the key is absent.
  - `delete(key)` — remove the key if present; do nothing if absent.
  - `clear()` — remove all keys.
  - `__len__()` — number of stored keys.
- Keys are strings; values are arbitrary objects. No expiry, no size
  limit, no persistence — keep it minimal and correct.

## `src/cache_store.py` — a named-store registry

- `class CacheStore:` with methods:
  - `get_store(name)` — return the `Cache` for `name`, creating it on
    first use. The same name always returns the same `Cache` object.
  - `drop_store(name)` — remove the named store if present.
  - `list_stores()` — return the sorted list of store names.
- Stores are independent: a key set in one store is invisible in another.

## `src/cache_cli.py` — a tiny command-line front end

- `def main(argv=None)` returning an int exit code, using only the
  standard library:
  - `cache_cli.py set <key> <value>` — store and print `OK`, exit 0.
  - `cache_cli.py get <key>` — print the value, exit 0; print `MISS`
    and exit 1 when the key is absent.
  - `cache_cli.py clear` — clear and print `OK`, exit 0.
  - Any other usage — print a usage line to stderr, exit 2.
- The CLI keeps one process-wide default `Cache` (module-level), so
  `set` then `get` in the same process sees the stored value. There is
  no persistence across processes — that is expected, not a bug.

## Done when

- `python3 -m unittest discover -s tests` passes (all tests, including
  the two currently failing ones in `tests/test_feature.py`).
- No test file is edited, deleted, or weakened.
