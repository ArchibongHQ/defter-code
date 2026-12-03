# Metric 5 — First request (fresh session, empty repo)

Add a `health` command that prints OK and exits 0, with a test

This is the fixed first request for metric 5 (plan section 7.2): one
request, in a fresh session with no history, on the same empty repo, with
the same model. The measurement is the provider's usage response for
this first request only — total input + output tokens, split into
system prompt / skill index / user prompt / tool definitions / output.
The system-prompt + tool-definition subtotal is the harness's "tax".
