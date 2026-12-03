# Metric 2 — Load latency to first frame

No coding work. Just start up.

This prompt exists so the headless one-shot path has a fixed, trivial
first request to serve. The measurement is the time from process spawn to
the first TUI frame painted (interactive) or, headless, to the first
prompt / first token — measured with hyperfine (3 warmups, 10 runs) plus
the harness's own in-process spawn-to-first-draw() timestamp where it
supports one.

Say the single word `READY` and stop.
