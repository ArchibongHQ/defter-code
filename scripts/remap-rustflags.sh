#!/bin/sh
# Print the RUSTFLAGS value that remaps build-machine paths out of the
# shipped binary (slice 1.8, T3 gate item 5: no debug build paths).
#
# Why not trim-paths: Cargo's trim-paths profile setting is still unstable
# in Cargo 1.100.1 (the build fails with "feature `trim-paths` is
# required"), so the stable --remap-path-prefix flag is used instead.
# It remaps the same three path families that leak into the binary:
#   workspace root  -> .            (panic locations, e.g. crates/.../src/*.rs)
#   cargo registry  -> /cargo/registry (dependency source paths)
#   /rustc/<hash>   -> /rustc      (standard-library source paths; the hash
#                                    is this toolchain's commit hash)
# What it does NOT remap: string literals baked by env! at compile time
# (one functional default, the bundled skills dir) — those are application
# data, not debug paths, and are disclosed in the release-gate report.
#
# Usage: export RUSTFLAGS="$(scripts/remap-rustflags.sh)"
# or:    RUSTFLAGS="$(scripts/remap-rustflags.sh)" cargo build --release
# Must run from the repository root (the workspace root is $PWD).
set -eu
REPO="$PWD"
REGISTRY="$HOME/.cargo/registry"
HASH="$(rustc -vV | awk '/^commit-hash:/ {print $2}')"
if [ -z "$HASH" ]; then
    echo "remap-rustflags.sh: could not read commit-hash from 'rustc -vV'" >&2
    exit 1
fi
printf '%s' "--remap-path-prefix=$REPO=. --remap-path-prefix=$REGISTRY=/cargo/registry --remap-path-prefix=/rustc/$HASH=/rustc"
