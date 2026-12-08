#!/usr/bin/env bash
# DefterCode CI — local script (plan §5 slice 0.2), and the gate the remote
# CI runs: .github/workflows/ci.yml installs the same pinned tools and
# calls this script on every PR, so local and remote CI are the same gate.
# Run from the repo root:  ./scripts/ci.sh
# Every step fails loudly (set -euo pipefail + explicit missing-binary
# checks). No step is faked: if a tool is missing, CI fails and says so.
set -euo pipefail
cd "$(dirname "$0")/.."

# Slice 1.8 (T3 §6 item 5): remap build-machine paths out of every binary
# this script builds (--remap-path-prefix via RUSTFLAGS; trim-paths is
# unstable in Cargo 1.100.1 and cannot be used). Exported once so
# clippy/tests/release share one fingerprint set and one rebuild. The
# release gate (scripts/rea-release-gate.py, build_paths) verifies the
# result. The same flags are used by scripts/build-release.sh and the
# dist build, so every shipped binary is remapped the same way.
export RUSTFLAGS="$(./scripts/remap-rustflags.sh)"

fail_missing() {
    echo "CI FAIL: required tool '$1' is not installed — $2" >&2
    exit 1
}

echo "== cargo fmt --check =="
cargo fmt --all -- --check

echo "== cargo clippy -- -D warnings =="
cargo clippy --workspace --all-targets -- -D warnings

echo "== clean-room grep =="
# Word-boundary grep (-w): the plan's §1.3 pattern without -w false-positives
# on words like "frozen" / "synchronous". Any hit fails CI.
# The pattern is built from fragments so this script does not match itself.
# EXCEPTION (integration, 3 Dec 2026): bench/ is excluded. It is
# comparison-target configuration data — it must name the harnesses being
# benchmarked (binary names, versions, commands) to invoke them — and it is
# Python/config data, never compiled into the Rust binary. That is the same
# class as the plan §1.3 exception ("this plan, the research files"). The
# shipped-binary requirement is enforced by the separate binary-strings
# step below, which is the actual release gate.
# EXCEPTION (deferred-features doc, 3 Dec 2026): docs/deferred/ is excluded
# for the same reason. docs/deferred/DEFERRED_FEATURES.md must name the
# comparator harnesses for traceability — that is the point of the document —
# and it is reference prose, never compiled into the Rust binary. The
# binary-strings step below remains the release gate.
# EXCEPTION (grep exclusions, Peter approved 3 Dec 2026 ~20:56 WAT):
# --exclude-dir=.git — version-control metadata is not source; without it,
# any historical commit message naming a comparator fails CI forever.
# --exclude=AGENTS.md — standing-rules prose (same exception class as
# docs/deferred/: reference prose, never compiled into the Rust binary).
# The binary-strings step below remains the release gate for both.
# EXCEPTION (__pycache__, applied 4 Dec 2026 — same fix as slice 1.8
# staging): a compiled .pyc holds the assembled grep pattern (the gate
# builds it from fragments so the script does not match itself), so
# scripts/__pycache__/ must be excluded or CI fails on its own artefact.
# EXCEPTION (slice 1.8): docs/phase1/BENCHMARK.md is excluded. It is
# the benchmark record — measurement data (result tables + the verbatim
# command block), same class as bench/; the naming rule confines
# comparator names to exactly those places.
# EXCEPTION (coordinator decision, 4 Dec 2026 — same class as bench/ and
# docs/deferred/): skills/ is excluded. It holds bundled skill prose
# (reference data, loaded from disk at runtime, never compiled into the
# Rust binary) — including a vendored install-guide skill that must name
# the harnesses it wires (the command differs per harness; rewriting it
# would break the skill). The binary-strings step below remains the
# release gate for anything that ships in the binary.
PATTERN="open""code|her""mes|no""us|ze""n|darwin""ian|hon""cho|me""m0"
if grep -riw -E "$PATTERN" \
    --exclude-dir=target --exclude-dir=bench --exclude-dir=deferred --exclude-dir=.git --exclude-dir=__pycache__ --exclude-dir=skills --exclude=Cargo.lock --exclude=AGENTS.md --exclude=BENCHMARK.md --exclude=*.pyc . ; then
    echo "CI FAIL: clean-room grep found a forbidden name (see above)" >&2
    exit 1
fi
echo "clean-room grep: no matches"

echo "== cargo audit =="
if command -v cargo-audit >/dev/null 2>&1; then
    # --no-yanked: the yanked registry check times out on this egress
    # (210 "request could not be completed in the allotted timeframe"
    # errors on two full runs, 3 Dec 2026). Yanked coverage still comes
    # from `cargo deny check` (advisories) below, which passed.
    cargo audit --no-yanked
else
    fail_missing "cargo-audit" "install pinned cargo-audit (see WORKSPACE.md §CI tools) and re-run"
fi

echo "== cargo deny =="
if command -v cargo-deny >/dev/null 2>&1; then
    cargo deny check
else
    fail_missing "cargo-deny" "install pinned cargo-deny (see WORKSPACE.md §CI tools) and re-run"
fi

echo "== tests =="
if command -v cargo-nextest >/dev/null 2>&1; then
    cargo nextest run --workspace
else
    # TODO: install cargo-nextest pinned (index slowness blocked it in
    # Phase 0 — see WORKSPACE.md). Fall back to cargo test; this is an
    # honest fallback, not a faked nextest pass.
    echo "NOTE: cargo-nextest not installed — falling back to cargo test (TODO: install nextest)"
    cargo test --workspace
fi

echo "== TUI smoke test (no TTY) =="
cargo run -q -p defter-tui -- --smoke-test

echo "== clean-room: shipped binary strings =="
# Plan §1.3's actual release requirement: the shipped binary must contain
# no reference-project names. Build release binaries, then scan their
# strings. bench/ is excluded from the source grep above, so this step is
# what catches a name leaking into the binary through any path.
cargo build --release -q
if command -v strings >/dev/null 2>&1; then
    if strings -a target/release/defter target/release/defter-tui target/release/defter-driver | grep -iw -E "$PATTERN"; then
        echo "CI FAIL: clean-room binary strings found a forbidden name (see above)" >&2
        exit 1
    fi
else
    fail_missing "strings" "install binutils and re-run"
fi
echo "binary strings: no matches"

echo "== size check (target, not a hard fail) =="
# Size gate (Peter, 3 Dec 2026 ~20:58 WAT): 15 MB is a TARGET, not a
# hard fail. Report the stripped release binary sizes; warn when over
# 15 MB and block the RELEASE pending the raise record
# (docs/phase1/SIZE_GATE_RAISE.md: new number + what drove it +
# alternatives considered). CI does NOT fail on size alone — an
# over-target binary prints the block notice and CI still passes.
# No raise has been needed yet (musl defter 10.1 MB).
# Plan §8.3 B3: the sizes below are the INSTALLED binaries, never the
# download archives (the gate is measured on the installed binary).
SIZE_LIMIT=15728640
SIZE_OVER=0
for SIZE_BIN in target/x86_64-unknown-linux-musl/release/defter \
               target/x86_64-unknown-linux-musl/release/defter-driver \
               target/x86_64-unknown-linux-musl/release/defter-tui \
               target/release/defter; do
    if [ -f "$SIZE_BIN" ]; then
        SIZE_BYTES=$(stat -c%s "$SIZE_BIN")
        echo "size: $SIZE_BIN = $SIZE_BYTES bytes (target $SIZE_LIMIT)"
        if [ "$SIZE_BYTES" -gt "$SIZE_LIMIT" ]; then
            SIZE_OVER=1
        fi
    fi
done
if [ "$SIZE_OVER" -eq 1 ]; then
    echo "SIZE WARNING: a release binary is over the 15 MB target." >&2
    echo "RELEASE BLOCKED pending docs/phase1/SIZE_GATE_RAISE.md (new number + driver + alternatives considered). CI does not fail on size alone." >&2
fi

echo "CI PASS"
