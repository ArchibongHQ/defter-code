#!/usr/bin/env bash
# aarch64 musl smoke test (audit gap G-5).
#
# Builds the release binaries for aarch64-unknown-linux-musl, then runs
# each one's non-interactive entry point and scans the shipped binaries'
# strings with the same clean-room pattern as scripts/ci.sh.
#
# How the binaries build: the workspace has C dependencies (aws-lc-sys,
# rusqlite bundled, git2, ring), so the aarch64 musl build needs a C
# compiler that targets MUSL, not glibc. Proven 8 Dec 2026, all on the
# usual x86_64 dev box:
#   - No C cross-compiler at all: `cargo check` fails in aws-lc-sys
#     v0.47.0 — cc-rs `failed to find tool "aarch64-linux-musl-gcc"`.
#   - glibc cross-gcc (`gcc-aarch64-linux-gnu`): every crate compiles,
#     but the final link fails — the C objects reference glibc-only
#     symbols musl does not provide (`__memcpy_chk`, `__memmove_chk`,
#     `__memset_chk`, `__vsnprintf_chk`, `__fprintf_chk`, `open64`,
#     `stat64`, `mmap64`, ...). A glibc cross-gcc CANNOT build this
#     target; do not try it. (The same failure awaits a native aarch64
#     glibc gcc — host arch changes nothing about the link.)
#   - musl.cc prebuilt `aarch64-linux-musl-cross` (gcc 11.2.1, SHA256
#     c9098178...): unusable here — the toolchain binaries are 32-bit
#     i386 executables and segfault on this VM (`--version` exits 139).
#   - Zig 0.17.1 (`zig cc -target aarch64-linux-musl`): WORKS. Zig ships
#     musl headers, so the C objects reference plain `open`/`stat` and
#     link cleanly against Zig's bundled musl libc (self-contained
#     linking is switched off for this build — see below).
#     uses Zig when it is on PATH, else a real `aarch64-linux-musl-gcc`
#     (musl-cross toolchain) when one is installed, else it fails loudly
#     with install instructions. `cross` + a container engine is the
#     other route (no container engine on the usual dev box; the GitHub
#     runners have Docker).
#
# How the binaries run:
#   - natively, when this machine IS aarch64 (e.g. the ubuntu-24.04-arm
#     GitHub Actions runner — that is where this runs in remote CI);
#   - under qemu-aarch64(-static) on an x86_64 machine, when it is
#     installed (apt: qemu-user-static; no aarch64 hardware needed).
# If neither is available the test FAILS LOUDLY and says what is needed —
# it never silently passes.
#
# Usage: ./scripts/aarch64-smoke-test.sh   (from the repo root)
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET="aarch64-unknown-linux-musl"
export RUSTFLAGS="$(./scripts/remap-rustflags.sh)"

# Pick the musl-targeting C toolchain (see header). Zig first: `zig cc`
# is both compiler and linker, but cargo needs a single-path linker, so
# the command goes through a small wrapper created here. A real
# aarch64-linux-musl-gcc is accepted as-is. Anything glibc is refused:
# it compiles, then fails the link with undefined __*_chk / *64 symbols.
if [ -z "${CC_aarch64_unknown_linux_musl:-}" ] \
    && [ -z "${CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER:-}" ]; then
    if command -v zig >/dev/null 2>&1; then
        ZIG_WRAPPER_DIR="$(mktemp -d)"
        trap 'rm -rf "$ZIG_WRAPPER_DIR"' EXIT
        ZIG_WRAPPER="$ZIG_WRAPPER_DIR/zigcc-aarch64-musl"
        # The wrapper translates the Rust triple into a Zig triple.
        # cc-rs passes `--target=aarch64-unknown-linux-musl` (clang form),
        # but Zig parses `unknown` as the OS and rejects it
        # ("UnknownOperatingSystem") — Zig wants `aarch64-linux-musl`.
        # rustc also passes `-Wl,--fix-cortex-a53-843419` at link time, a
        # GNU-ld-only erratum workaround Zig's linker rejects
        # ("unsupported linker arg"). The wrapper drops both flags and
        # adds the Zig triple instead; every other flag passes through
        # unchanged. (Dropping the erratum workaround matches what
        # cargo-zigbuild does; the smoke test runs on qemu / the arm
        # runner, neither of which needs it.)
        cat > "$ZIG_WRAPPER" <<'WRAPPER_EOF'
#!/bin/sh
# zig cc wrapper for aarch64-linux-musl: drop the Rust-triple --target
# flag (Zig cannot parse it) and the GNU-ld-only --fix-cortex-a53-843419
# linker flag, add the Zig triple instead.
filtered=""
for a in "$@"; do
  case "$a" in
    --target=aarch64-unknown-linux-musl|-Wl,--fix-cortex-a53-843419) ;;
    *) filtered="$filtered
$a" ;;
  esac
done
IFS='
'
# shellcheck disable=SC2086
set -- $filtered
unset IFS
exec zig cc -target aarch64-linux-musl "$@"
WRAPPER_EOF
        chmod +x "$ZIG_WRAPPER"
        export CC_aarch64_unknown_linux_musl="$ZIG_WRAPPER"
        export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$ZIG_WRAPPER"
        # Let Zig own the C runtime: rustc's self-contained linking passes
        # its own musl crt files (crt1.o etc.) and Zig adds its own too,
        # so the link fails with `duplicate symbol: _start` / `_start_c`.
        # With self-contained linking off, rustc passes no crt files and
        # Zig supplies them plus its bundled musl libc; the binary is
        # still static (rustc passes -static). Tried and rejected:
        # `-nostdlib` on the link does NOT stop Zig adding its crt1.o,
        # and then `-lc` resolves to nothing (`undefined symbol: memcpy`).
        # The flag goes in RUSTFLAGS (verified 8 Dec 2026: it reaches
        # rustc as the only link-self-contained value); the target-
        # specific CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS
        # env var did NOT take effect here — the link still passed
        # rustc's crt files with it set. The --remap-path-prefix flags
        # are kept so the release gate's path remapping still applies.
        export RUSTFLAGS="$(./scripts/remap-rustflags.sh) -C link-self-contained=no"
        echo "using Zig C toolchain: zig cc -target aarch64-linux-musl"
    elif command -v aarch64-linux-musl-gcc >/dev/null 2>&1; then
        export CC_aarch64_unknown_linux_musl=aarch64-linux-musl-gcc
        export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=aarch64-linux-musl-gcc
        echo "using musl cross toolchain: aarch64-linux-musl-gcc"
    else
        echo "AARCH64 SMOKE TEST FAIL: no musl-targeting C compiler found." >&2
        echo "  Install Zig (https://ziglang.org/download/ — 0.17.1 verified" >&2
        echo "  8 Dec 2026) and put it on PATH, or install a real" >&2
        echo "  aarch64-linux-musl-gcc (musl-cross toolchain)." >&2
        echo "  A glibc cross-gcc (gcc-aarch64-linux-gnu) will NOT work:" >&2
        echo "  it compiles, then the link fails on undefined __*_chk / *64" >&2
        echo "  symbols that musl does not provide." >&2
        exit 1
    fi
fi

echo "== build release ($TARGET) =="
cargo build --release --target "$TARGET" -q

BIN_DIR="target/$TARGET/release"
for BIN in defter defter-tui defter-driver; do
    if [ ! -f "$BIN_DIR/$BIN" ]; then
        echo "AARCH64 SMOKE TEST FAIL: $BIN_DIR/$BIN was not built" >&2
        exit 1
    fi
done

echo "== binary identity =="
file "$BIN_DIR/defter" "$BIN_DIR/defter-tui" "$BIN_DIR/defter-driver"
for BIN in defter defter-tui defter-driver; do
    if ! file "$BIN_DIR/$BIN" | grep -q "aarch64"; then
        echo "AARCH64 SMOKE TEST FAIL: $BIN_DIR/$BIN is not an aarch64 binary" >&2
        exit 1
    fi
done

# Pick how to execute an aarch64 binary on this machine.
ARCH="$(uname -m)"
if [ "$ARCH" = "aarch64" ]; then
    RUN=()
elif command -v qemu-aarch64-static >/dev/null 2>&1; then
    RUN=(qemu-aarch64-static)
elif command -v qemu-aarch64 >/dev/null 2>&1; then
    RUN=(qemu-aarch64)
else
    echo "AARCH64 SMOKE TEST FAIL: no way to run an aarch64 binary here." >&2
    echo "  This machine is $ARCH with no qemu-aarch64 installed." >&2
    echo "  Install qemu-user-static (apt), or run on aarch64 hardware" >&2
    echo "  (the ubuntu-24.04-arm GitHub Actions runner runs this natively)." >&2
    exit 1
fi
echo "run method: ${RUN[*]:-native}"

echo "== run each binary's non-interactive entry point =="
"${RUN[@]}" "$BIN_DIR/defter" --help >/dev/null
"${RUN[@]}" "$BIN_DIR/defter" --version
"${RUN[@]}" "$BIN_DIR/defter-tui" --smoke-test
"${RUN[@]}" "$BIN_DIR/defter-driver" --protocol-version

echo "== clean-room: shipped binary strings =="
# Same pattern as scripts/ci.sh, built from fragments so this script does
# not match itself. Any hit fails the test.
PATTERN="open""code|her""mes|no""us|ze""n|darwin""ian|hon""cho|me""m0"
if command -v strings >/dev/null 2>&1; then
    if strings -a "$BIN_DIR/defter" "$BIN_DIR/defter-tui" "$BIN_DIR/defter-driver" | grep -iw -E "$PATTERN"; then
        echo "AARCH64 SMOKE TEST FAIL: clean-room binary strings found a forbidden name (see above)" >&2
        exit 1
    fi
else
    echo "AARCH64 SMOKE TEST FAIL: required tool 'strings' is not installed — install binutils" >&2
    exit 1
fi
echo "binary strings: no matches"

echo "== size check (target, not a hard fail) =="
# Same 15 MB target as scripts/ci.sh; over-target warns, does not fail.
SIZE_LIMIT=15728640
SIZE_OVER=0
for SIZE_BIN in "$BIN_DIR/defter" "$BIN_DIR/defter-tui" "$BIN_DIR/defter-driver"; do
    SIZE_BYTES=$(stat -c%s "$SIZE_BIN")
    echo "size: $SIZE_BIN = $SIZE_BYTES bytes (target $SIZE_LIMIT)"
    if [ "$SIZE_BYTES" -gt "$SIZE_LIMIT" ]; then
        SIZE_OVER=1
    fi
done
if [ "$SIZE_OVER" -eq 1 ]; then
    echo "SIZE WARNING: an aarch64 release binary is over the 15 MB target (see scripts/ci.sh size gate)." >&2
fi

echo "AARCH64 SMOKE TEST PASS"
