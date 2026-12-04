#!/usr/bin/env bash
# Canonical release build (slice 1.8, T3 §6 item 5 / plan §8.3 B3).
# Builds with build-machine paths remapped out of the binary
# (--remap-path-prefix via RUSTFLAGS; see scripts/remap-rustflags.sh).
# The release gate verifies the result (build_paths check).
#
# Usage: ./scripts/build-release.sh [cargo build args...]
#   ./scripts/build-release.sh
#   ./scripts/build-release.sh --target x86_64-unknown-linux-musl
# For cargo-dist, set the same flags in the environment instead:
#   RUSTFLAGS="$(./scripts/remap-rustflags.sh)" cargo dist build ...
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTFLAGS="$(./scripts/remap-rustflags.sh)"
exec cargo build --release "$@"
