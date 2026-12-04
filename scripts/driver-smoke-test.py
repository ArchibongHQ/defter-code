#!/usr/bin/env python3
"""Coding-agent-side smoke test for DefterCode driver mode (Mode B, slice 1.5).

Drives the built `defter-driver` binary over stdio NDJSON on a REAL
coding task in a throwaway fixture repo:

  1. write src/lib.rs with a function,
  2. write a test for it,
  3. run `cargo test` through the driver and check it passes.

Records wall-clock, tool calls, and the driver log's token accounting
(every driver event line must carry llm_tokens: 0 — Mode B burns zero
LLM tokens by construction).

Usage:
    python3 scripts/driver-smoke-test.py [--binary PATH] [--keep]

--keep leaves the fixture repo and driver log in the temp dir and
prints their paths instead of deleting them.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent


def send(proc, obj):
    line = json.dumps(obj)
    proc.stdin.write(line + "\n")
    proc.stdin.flush()


def recv(proc):
    line = proc.stdout.readline()
    if not line:
        raise RuntimeError("driver closed stdout unexpectedly; stderr:\n"
                           + proc.stderr.read().decode(errors="replace"))
    return json.loads(line)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", default=None,
                    help="defter-driver binary (default: cargo build it first)")
    ap.add_argument("--keep", action="store_true",
                    help="keep the fixture repo and driver log")
    args = ap.parse_args()

    binary = args.binary
    if binary is None:
        binary = str(REPO / "target" / "debug" / "defter-driver")
        subprocess.run(["cargo", "build", "-p", "defter-driver"],
                       cwd=REPO, check=True,
                       env={**os.environ, "PATH": os.environ["PATH"]})
    binary = str(Path(binary).resolve())
    if not Path(binary).is_file():
        print(f"binary not found: {binary}", file=sys.stderr)
        return 1

    tmp = Path(tempfile.mkdtemp(prefix="defter-driver-smoke-"))
    home = tmp / "home"
    proj = tmp / "proj"
    data = tmp / "data"
    for d in (home, proj, data):
        d.mkdir(parents=True)
    # Fixture repo: a minimal Rust library the driver will complete.
    (proj / "Cargo.toml").write_text(
        '[package]\nname = "smoke-fixture"\nversion = "0.1.0"\nedition = "2021"\n')
    (proj / "src").mkdir()
    (proj / "src" / "lib.rs").write_text("// filled in by the driver\n")

    # The driver inherits its environment (including the toolchain
    # lookup): HOME is a fresh temp dir so the rustup shim needs the
    # real RUSTUP_HOME / CARGO_HOME, else `cargo` cannot choose a
    # toolchain. Neither variable is a key, so the fail-closed check
    # is unaffected.
    env = {
        "PATH": os.environ["PATH"],
        "HOME": str(home),
        "RUSTUP_HOME": os.environ.get(
            "RUSTUP_HOME", str(Path.home() / ".rustup")),
        "CARGO_HOME": os.environ.get(
            "CARGO_HOME", str(Path.home() / ".cargo")),
    }
    proc = subprocess.Popen(
        [binary,
         "--project-root", str(proj),
         "--data-dir", str(data),
         "--skills-dir", str(REPO / "seed" / "skills")],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, text=True, env=env)
    log_path = tmp / "driver-stderr.log"
    started = time.monotonic()
    tool_calls = 0
    try:
        send(proc, {"jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {"protocol_version": "1.0",
                               "client_name": "agent-smoke-test",
                               "client_version": "1.0"}})
        init = recv(proc)
        assert "error" not in init, init
        assert init["result"]["protocol_version"] == "1.0", init

        def call(call_id, name, arguments, approved=False):
            nonlocal tool_calls
            tool_calls += 1
            params = {"name": name, "arguments": arguments}
            if approved:
                params["approved"] = True
            send(proc, {"jsonrpc": "2.0", "id": call_id,
                        "method": "tools/call", "params": params})
            out = recv(proc)
            assert "error" not in out, out
            assert out["result"]["isError"] is False, out
            return out

        # 1. Add the function.
        call(2, "write",
             {"path": "src/lib.rs",
              "content": "/// Add two integers.\npub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n"},
             approved=True)
        # 2. Add a test for it.
        call(3, "write",
             {"path": "tests/add.rs",
              "content": "#[test]\nfn adds_two_integers() {\n    assert_eq!(smoke_fixture::add(2, 3), 5);\n}\n"},
             approved=True)
        # 3. Run the test suite through the driver.
        out = call(4, "bash", {"command": "cargo test --quiet"})
        assert "test result: ok" in out["result"]["content"][0]["text"], out

        send(proc, {"jsonrpc": "2.0", "id": 5, "method": "shutdown",
                    "params": {}})
        down = recv(proc)
        assert down["result"]["ok"] is True, down
    finally:
        try:
            proc.stdin.close()
        except BrokenPipeError:
            pass
        rc = proc.wait(timeout=30)
        log_path.write_text(proc.stderr.read())
    wall_ms = int((time.monotonic() - started) * 1000)

    # Token accounting: every driver event line must record zero LLM tokens.
    llm_tokens = []
    for line in log_path.read_text().splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if "llm_tokens" in event:
            llm_tokens.append(event["llm_tokens"])
    assert rc == 0, f"driver exited {rc}; log:\n{log_path.read_text()}"
    assert llm_tokens, "no token-accounting lines in driver log"
    assert all(t == 0 for t in llm_tokens), f"non-zero LLM tokens: {llm_tokens}"

    summary = {
        "task": "add a function + test + run cargo test, via defter-driver",
        "binary": binary,
        "fixture": str(proj),
        "driver_log": str(log_path),
        "exit_code": rc,
        "wall_clock_ms": wall_ms,
        "tool_calls": tool_calls,
        "llm_tokens_driver": sum(llm_tokens),
        "llm_token_lines": len(llm_tokens),
        "cargo_test": "passed",
    }
    print(json.dumps(summary, indent=2))
    if args.keep:
        print(f"kept fixture repo: {proj}")
        print(f"kept driver log: {log_path}")
    else:
        import shutil
        shutil.rmtree(tmp, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
