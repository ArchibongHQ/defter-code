# DefterCode Phase 0 — Slice 0.1: Toolchain

Date: 3 Dec 2026 (WAT)
Staging: `~/workspace/scratch/deftercode-phase0-2026-12-03/slice-0.1-toolchain/`
Plan ref: `~/workspace/scratch/deftercode-plan-2026-12-03/DEFTERCODE_PLAN.md` §5 Phase 0 slice 0.1, §2.2.

## 1. What was installed

| Component | Version | Source / command |
|---|---|---|
| rustup | 1.29.3 | Official installer, `https://sh.rustup.rs` (verified from https://rustup.rs, which lists `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh`). Script saved as `rustup-init.sh` in this dir for the record; run as `sh rustup-init.sh -y --default-toolchain none`. |
| Rust toolchain | **1.100.1** stable — `rustc 1.100.1 (20ddd0171 2026-11-25)`, channel updated 2026-11-27 | `rustup toolchain install 1.100.1`, then `rustup default 1.100.1` |
| rustfmt / clippy | bundled with 1.100.1 (default profile components) | — |
| musl targets | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl` |
| cross | 0.2.5 (latest stable on crates.io, 3 Dec 2026) | `cargo install cross --version 0.2.5 --locked` — succeeded, 3m 41s compile. Log: `cargo-install-cross.log`. One non-fatal warning: `dunce v1.0.2` in cross's own Cargo.lock is yanked. |
| cargo-dist | 0.34.0 (latest stable on crates.io, 3 Dec 2026) | **Prebuilt release binary, NOT `cargo install`.** `cargo install cargo-dist --version 0.34.0 --locked` was attempted twice and both times stalled in the second `Updating crates.io index` step: the sparse-index fetch repeatedly failed with `transfer too slow: failed to transfer more than 10 bytes in 30s (transferred 0 bytes)` (403 such warnings in attempt 1's log, killed after ~5 min; attempt 2 same stall). The egress proxy is the bottleneck — a direct curl to `index.crates.io` took 26 s for a small file, while GitHub downloads complete in seconds. Fallback, all verified: downloaded `cargo-dist-x86_64-unknown-linux-musl.tar.xz` (6,664,072 bytes) + `.sha256` from the official GitHub release `axodotdev/cargo-dist` tag `v0.34.0`; SHA-256 verified (`f274b9889e93333a52cdcab86b93ab04b875b8ef4eebc7f8589514e0aff827e6`); extracted; installed the contained `dist` binary as `~/.cargo/bin/cargo-dist`. Tarball + checksum + release metadata kept in this dir (`cargo-dist-0.34.0-x86_64-unknown-linux-musl.tar.xz*`, `cargo-dist-release.json`). Logs: `cargo-install-cargo-dist.log`, `cargo-install-cargo-dist-retry1.log`. Retrying `cargo install` later (when the proxy is healthy) is optional — the installed binary is byte-identical to the release artefact and version-verified below. |

## 2. PATH

rustup installs into `$HOME/.cargo` and `$HOME/.rustup` and prepends `$HOME/.cargo/bin` to PATH.
The installer wrote the exact line into `~/.cargo/env`:

```sh
. "$HOME/.cargo/env"   # For sh/ash/dash/pdksh/zsh
```

That file exports:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

For any non-login shell (including this agent's exec sessions) the PATH must be set explicitly, e.g.:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## 3. Draft rust-toolchain.toml

`rust-toolchain.toml` in this directory (coordinator to place in the repo root):

```toml
[toolchain]
channel = "1.100.1"
targets = ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"]
components = ["rustfmt", "clippy"]
profile = "default"
```

## 4. Caveats

1. **Shell runs as root with HOME=/home/hatch.** The exec environment reports `uid=0(root)` with `$HOME=/home/hatch`, and there is no `hatch` user in passwd. rustup therefore installed into `/home/hatch/.cargo` and `/home/hatch/.rustup` owned by root, and warned: `$HOME differs from euid-obtained home directory: you may be using sudo`. The install itself succeeded; this is a property of this VM's agent shell, not a rustup failure. If a non-root user ever runs cargo here, ownership of `~/.cargo` / `~/.rustup` will need reconciling.
2. **No musl C linker on the box.** `musl-gcc` is not installed, `musl-tools` is not installed, `/usr/lib/x86_64-linux-musl` does not exist; only system `gcc`/`cc` (glibc) are present. Consequences:
   - Pure-Rust musl builds work via rustc's self-contained linking (`-C link-self-contained=yes`, supported for musl targets since Rust 1.68); the workspace should set this in `.cargo/config.toml` for the musl targets (slice 0.2's job).
   - Any crate with a C dependency (e.g. `ring`, `openssl-sys` — the plan avoids OpenSSL via rustls, but `git2` links libgit2's C code) will fail to link for musl without a musl cross-gcc. That is what `cross` is for (see caveat 3).
   - `aarch64-unknown-linux-musl` additionally needs an aarch64 musl cross-linker for any C code; same `cross` route.
3. **`cross` needs a container engine — none is installed.** Neither `docker` nor `podman` exists on this VM. `cross` itself installed fine, but `cross build --target *-musl` will fail until a container engine is available (or `CROSS_CONTAINER_ENGINE` points at one). Options for the coordinator: install Docker/Podman (needs root + a package source — not done here, out of slice scope), or use `cargo build --target x86_64-unknown-linux-musl` with self-contained linking for pure-Rust crates and defer `cross` to CI. Recorded, not silently worked around.
4. **`cargo install` of cargo-dist failed twice on the network, not on the tool.** See the cargo-dist row in §1: both attempts stalled in the sparse-index update (`transfer too slow`, 0 bytes in 30 s, hundreds of retries). The prebuilt GitHub release binary (SHA-256 verified) is the installed artefact instead. `cargo install` of cross worked on the first attempt, so this is intermittent egress slowness, not a general cargo failure. If a later slice needs a `cargo install` of anything large, expect the same stall risk and prefer prebuilt release binaries or retry when the proxy is healthy.
5. **Installs are slow on this box** (~1.5 shared vCPUs): the 1.100.1 toolchain download took ~113 s; `cargo install cross` took 3m 41s of compile.
6. **Musl smoke test PASSES without musl-gcc.** `musl-smoke/` in this dir: a trivial `fn main` built with `RUSTFLAGS="-C link-self-contained=yes" cargo build --release --target x86_64-unknown-linux-musl` links and runs (`file`: `ELF 64-bit LSB pie executable, x86-64, static-pie linked`; `ldd`: `statically linked`; output `musl smoke ok`). So pure-Rust musl builds need no system musl toolchain — but the workspace should still set `link-self-contained=yes` for the musl targets in `.cargo/config.toml` (slice 0.2's job), and any C-code dependency still needs `cross` + a container engine (caveat 3).

## 5. Verification (verbatim)

Run with `export PATH="$HOME/.cargo/bin:$PATH"` first. Full logs in this directory:
`rustup-install.log`, `rustup-toolchain-install.log`, `rustup-default.log`,
`rustup-targets.log`, `cargo-install-cross.log`, `cargo-install-cargo-dist.log`.

```text
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)

$ cargo --version
cargo 1.100.1 (3acc79c0c 2026-11-05)

$ rustup --version
rustup 1.29.3 (edbc831ce 2026-11-02)
info: This is the version for the rustup toolchain manager, not the rustc compiler.
info: the currently active `rustc` version is `rustc 1.100.1 (20ddd0171 2026-11-25)`

$ rustup show
Default host: x86_64-unknown-linux-gnu
rustup home:  /home/hatch/.rustup

installed toolchains
--------------------
1.100.1-x86_64-unknown-linux-gnu (active, default)

active toolchain
----------------
name: 1.100.1-x86_64-unknown-linux-gnu
active because: overridden by '/home/hatch/workspace/scratch/deftercode-phase0-2026-12-03/slice-0.1-toolchain/rust-toolchain.toml'
installed targets:
  aarch64-unknown-linux-musl
  x86_64-unknown-linux-gnu
  x86_64-unknown-linux-musl

$ rustup target list --installed
aarch64-unknown-linux-musl
x86_64-unknown-linux-gnu
x86_64-unknown-linux-musl

$ cross --version
cross 0.2.5
[cross] warning: unable to get metadata for package
[cross] note: Falling back to `cargo` on the host.
cargo 1.100.1 (3acc79c0c 2026-11-05)

$ cargo dist --version
cargo-dist 0.34.0

$ cargo-dist --version
cargo-dist 0.34.0

$ rustup component list --installed
cargo-x86_64-unknown-linux-gnu
clippy-x86_64-unknown-linux-gnu
rust-docs-x86_64-unknown-linux-gnu
rust-std-aarch64-unknown-linux-musl
rust-std-x86_64-unknown-linux-gnu
rust-std-x86_64-unknown-linux-musl
rustc-x86_64-unknown-linux-gnu
rustfmt-x86_64-unknown-linux-gnu
```

Notes on the verification run (3 Dec 2026, 13:11 UTC):
- `rustup show` reports the active toolchain as "overridden by .../slice-0.1-toolchain/rust-toolchain.toml" — the draft pin file in this staging dir is already being honoured by rustup when run from here. That is proof the draft file is valid; the coordinator's copy in the repo root will behave the same.
- `cross --version` prints two extra fallback lines when run outside a Cargo project (`unable to get metadata for package` / `Falling back to cargo on the host`) — cosmetic, not an error; `cross 0.2.5` is the version line.

## 6. Verification log

See `verification.log` (raw output of the commands in §5, run after all installs).

## 7. Musl smoke test (proves the musl target links with no musl-gcc)

`musl-smoke/` in this dir — trivial `fn main` printing `musl smoke ok`:

```text
$ RUSTFLAGS="-C link-self-contained=yes" cargo build --release --target x86_64-unknown-linux-musl
   Compiling musl-smoke v0.1.0 (...)
    Finished `release` profile [optimized] target(s) in 2.02s

$ file target/x86_64-unknown-linux-musl/release/musl-smoke
ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), static-pie linked, BuildID[sha1]=214d9ff4a91b6af7d66549073f427db41eaec4e1, not stripped

$ ./target/x86_64-unknown-linux-musl/release/musl-smoke
musl smoke ok

$ ldd target/x86_64-unknown-linux-musl/release/musl-smoke
	statically linked
```

Conclusion: pure-Rust musl builds work on this box today with self-contained linking; the workspace needs `link-self-contained=yes` for musl targets in `.cargo/config.toml` (slice 0.2). `aarch64-unknown-linux-musl` was installed but NOT smoke-tested (no aarch64 hardware/emulator here; `cross` + container engine is the route for it — see caveat 3).
