# m1-repo — fixed repo for metric 1 (tool-call latency)

A tiny, self-contained Python project. The benchmark script reads
`src/data_10k.txt` (exactly 10,240 bytes), searches `src/` for `FIXME`,
and runs `ls src` / `git status`. Nothing here does anything else.

Contents:
- `src/main.py` — entry point, prints a greeting.
- `src/utils.py` — two helpers, with `FIXME` markers for the search calls.
- `src/data_10k.txt` — exactly 10,240 bytes of deterministic text.
- `src/notes.md` — a short note.
