---
name: shell-use
description: Run shell commands safely and reproducibly
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# shell-use

## Purpose
Use the shell for real work without surprises: every command should be reviewable, bounded, and safe to re-run.

## When to use
Running builds, tests, searches, or one-off commands on the machine.

## Procedure
1. State what the command is for before running it, and prefer the narrowest command that does the job.
2. Pin the working directory explicitly. Never assume the current directory is the right one.
3. Set a timeout for any command that can hang, and cap its output. A command with unbounded output or no timeout is unfinished work.
4. Check the exit code and the output before acting on it. A zero exit code with an error in the output still needs investigation.
5. For a destructive command, list exactly what it will touch first, confirm the target, and keep a way to undo it. If in doubt, run the non-destructive preview first.
6. Record commands that matter (build, test, release) so the next person can run the same thing and get the same result.

## Rules
- Never run a command you do not understand, and never paste a command from an untrusted source without reading it first.
- Never run a destructive command on a path you have not verified.
- Never put a secret on a command line, in an environment variable that gets logged, or in a shell history file that is shared.
- Never run a long or heavy command in parallel with another heavy command on a small machine; run them one at a time.
- Do not chain commands with `&&` to hide a failure; check each step's result.

## Check before finishing
- The working directory, target, and timeout were explicit.
- The exit code was checked and the output was read.
- Nothing was deleted, overwritten, or published that was not intended.
