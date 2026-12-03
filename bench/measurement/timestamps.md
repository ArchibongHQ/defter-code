# Tool-call timestamp instrumentation spec

The harness under test must log, for every tool call, three in-process
millisecond timestamps (plan section 7.2, metric 1). The runner reads
this log; it never infers these numbers from wall-clock alone.

## Schema

One JSON object per line, appended to `tool_call_log.jsonl` in the run's
working directory (the runner looks for it at
`<rep-dir>/tool_call_log.jsonl`):

```json
{"seq": 1, "tool": "read", "tool_call_received_at": 1733220000123, "tool_start_at": 1733220000125, "tool_done_at": 1733220000131}
```

| Field | Meaning |
|---|---|
| `seq` | 1-based call number within the run, in execution order |
| `tool` | Tool name as invoked (`read`, `search`, `bash`, …) |
| `tool_call_received_at` | ms epoch when the harness received the COMPLETE tool call from the model (all arguments parsed, ready to dispatch) |
| `tool_start_at` | ms epoch when execution actually started (after approval gate, allowlist, and dispatch) |
| `tool_done_at` | ms epoch when the result was ready to return to the model |

## Derived metrics (computed by the runner)

- **Dispatch latency** = `tool_start_at - tool_call_received_at`
  (harness overhead only: approval, dispatch, queueing).
- **Execution latency** = `tool_done_at - tool_start_at`
  (the tool's own runtime, e.g. reading the file, running the shell).
- Model latency is excluded by construction: the clock starts when the
  complete tool call has already arrived from the model.

Report p50/p95 over the 20 calls of metric 1, dispatch and execution
separately, plus min/max.

## Rules for the harness implementer (Phase 1)

1. Timestamps are taken in-process, at the dispatch boundary — not
   reconstructed from logs afterwards.
2. `tool_call_received_at` is when the call is COMPLETE, not when the
   first streaming token arrived. A call that is still streaming does
   not count as received.
3. All three timestamps use the same clock (monotonic ms converted to
   epoch ms at log time, or epoch ms directly). Mixed clocks make the
   deltas meaningless.
4. If a call is denied by the approval gate, log it with
   `"denied": true` and `tool_start_at` / `tool_done_at` set to null —
   a denial is not a fast execution.
5. If the harness cannot emit this log, it must say so: the runner
   reports "not instrumented" for metric 1 rather than inventing
   numbers. An external wall-clock cross-check (transcript timestamps)
   is recorded alongside, but it is not a substitute.

## In-process first-frame timestamp (metric 2)

For load latency, the harness should also log one line to
`first_frame.json` in the run directory:

```json
{"spawn_to_first_draw_ms": 42, "cold": true}
```

`spawn_to_first_draw_ms` is process spawn → first `draw()` completing
in the TUI (interactive), or spawn → first prompt/first token (headless
one-shot). This is the in-process complement to the hyperfine
measurement; if absent, the hyperfine number is reported alone and
labelled as process-spawn-to-exit, not spawn-to-first-frame.
