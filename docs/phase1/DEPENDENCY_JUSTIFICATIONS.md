# Dependency justifications (plan §8.3, gate B2)

The release gate (`scripts/rea-release-gate.py`, `check_dependency_budget`)
enforces this file as an allowlist. A crate that trips a B2 rule without an
entry here FAILS the gate; a new dependency, a new duplicate, or a newly
linked subsystem stack blocks the release until it is justified here or
removed.

How sizes are measured: the gate measures each crate's `.rlib` size in the
release build directory, but only for crates actually LINKED into the
binary (a `cargo metadata` graph walk: normal edges only, proc-macro
crates and their dependencies excluded — they are compiled for the host
and loaded by rustc, never linked). On a native (host == target) build
the build directory mixes host crates with linked crates, so the linked
set is what keeps the budget honest; on the musl cross build the two
already coincide. A `.rlib` size is a **pre-LTO upper bound** on that
crate's contribution to the shipped binary, not the linked size — LTO and
dead-code elimination remove most of an unused API surface (the whole
shipped binary is 10.6 MB while the `.rlib` sizes below sum to far more).
The justification is therefore about *why the dependency is needed at
all*, not about its exact linked bytes. Sizes below are the musl release
build's `.rlib` sizes, measured 3 Dec 2026 (gnu sizes differ slightly;
`hyper_util` straddles the threshold between the two).

Entries use the `.rlib` name form (underscores, e.g. `async_openai`);
the gate normalises lock names the same way, so the two match.

## B2a — native dependencies over ~2 MB (.rlib, pre-LTO upper bound)

- `async_openai` (async-openai 0.43.0, 25.1 MB) — Direct dep of defter-core: the provider's OpenAI-compatible client (responses surface). A generated client for the whole API; only the responses/chat surface is used, so LTO removes the rest. The plan keeps a thin `LlmProvider` trait plus a raw-reqwest fallback (~300 lines) if this dep is ever dropped.
- `zerocopy` (0.8.66, 14.4 MB) — Transitive via ppv-lite86 ← rand: zero-copy parsing used by rand's internals. Only the used parts survive LTO.
- `tokio` (1.54.1, 11.9 MB) — Direct dep: the async runtime the loop, driver, and provider run on. Core 1.x pillar.
- `rustls` (0.23.47, 9.3 MB) — Transitive via reqwest / hyper-rustls: the TLS stack (rustls-tls, no OpenSSL). Core for HTTPS provider calls.
- `regex_automata` (0.4.19, 7.9 MB) — Transitive via regex / grep: the regex engine (search tool, skill matching). Core.
- `aws_lc_sys` (0.47.0, 7.6 MB) — Transitive via aws-lc-rs ← rustls: the TLS crypto backend (rustls default). C implementation of the crypto primitives.
- `git2` (0.21.0, 7.1 MB) — Direct dep of defter-core: Git operations (status/diff/log/branch/commit via libgit2). Core tool.
- `regex_syntax` (0.8.12, 7.0 MB) — Transitive via regex: the regex parser (companion to regex-automata).
- `futures_util` (0.3.34, 6.0 MB) — Transitive via futures / reqwest: async combinators used by the provider and driver.
- `ring` (0.17.14, 5.0 MB) — Transitive via rustls-webpki: the second TLS crypto backend. NOTE: both ring and aws-lc are linked (rustls uses aws-lc by default; rustls-webpki pulls ring). Follow-up, not a blocker: consolidate on one crypto backend. The duplication is recorded here, not hidden.
- `reqwest` (0.12.28 + 0.13.5, 4.9 MB largest) — Direct dep of defter-core (0.12, rustls-tls/json/stream, no default features) plus 0.13.5 via async-openai: the HTTP client for provider calls. The two versions are the B2b `reqwest` entry below.
- `serde_core` (1.0.229, 4.7 MB) — Transitive via serde / serde_json: serialisation core (all JSON and config handling).
- `clap_builder` (4.6.10, 4.7 MB) — Transitive via clap: the CLI parser engine (defter's subcommands and flags).
- `libgit2_sys` (0.18.8+1.9.7, 4.3 MB) — Transitive via git2: the libgit2 C bindings (the Git implementation itself).
- `libc` (0.2.191, 4.0 MB) — Direct dep: the libc interface (used by defter-core and the C dependencies). Core.
- `icu_properties` (2.4.0, 3.7 MB) — Transitive via icu_normalizer / idna_adapter ← reqwest URL handling: Unicode/IDNA data for URL parsing.
- `deranged` (0.5.9, 3.6 MB) — Transitive via time: date/time arithmetic (session timestamps, retention).
- `tracing_subscriber` (0.3.23, 3.5 MB) — Direct dep of defter-cli / defter-driver: structured logging (the loop's diagnostics).
- `aho_corasick` (1.1.5, 3.2 MB) — Transitive via regex / grep: the multi-pattern matcher (search tool).
- `nom` (7.1.3, 3.2 MB) — Transitive via eventsource-stream / terminfo: parser combinators (SSE stream parsing, terminal info).
- `winnow` (1.0.5 largest, 3.1 MB) — Transitive via toml / toml_parser: the parser engine for TOML config files. (Two versions — see the B2b `winnow` entry.)
- `ratatui_core` (0.1.2, 2.9 MB) — Transitive via ratatui: the TUI rendering core (the fullscreen terminal UI).
- `aws_lc_rs` (1.19.0, 2.7 MB) — Transitive via rustls: the Rust TLS crypto provider (aws-lc). Companion to aws-lc-sys.
- `typenum` (1.20.1, 2.7 MB) — Transitive via crypto-common / generic-array: type-level numbers for the crypto primitives.
- `ratatui_widgets` (0.3.2, 2.7 MB) — Transitive via ratatui: the TUI widget set (lists, tables, paragraphs).
- `libsqlite3_sys` (0.40.0, 2.7 MB) — Transitive via rusqlite: the SQLite C bindings (sessions/memory store).
- `itertools` (0.14.0, 2.6 MB) — Transitive via ratatui-core / ratatui-widgets / unicode-truncate: iterator utilities (TUI layout).
- `bstr` (1.14.0, 2.4 MB) — Transitive via globset / grep: byte-string handling (search tool).
- `icu_locale_core` (2.4.0, 2.2 MB) — Transitive via icu_properties / icu_provider: locale data for IDNA/URL handling.
- `rusqlite` (0.43.0, 2.2 MB) — Direct dep of defter-core: the SQLite interface (sessions, memory, ledger). Core store.
- `hyper_util` (hyper-util 0.1.21, 1.97 MB musl / 2.05 MB gnu) — Transitive via reqwest ← hyper: the HTTP utility layer (connection pooling, client/server helpers) for the provider HTTP stack. It straddles the ~2 MB threshold (just under on musl, just over on gnu) and is justified on both targets because it is the shared HTTP runtime support. Core.
- `toml` (0.9.12, 2.1 MB) — Direct dep of defter-core: TOML config parsing. Core.
- `ignore` (0.4.35, 2.1 MB) — Direct dep of defter-core: gitignore-aware file walking (search tool). Core.

## B2b — crates in two incompatible versions

"Incompatible" means Cargo would link two versions: different majors, or
(for 0.x) different minors. All of these are transitive duplicates from
the dependency graph; resolving one means updating the requiring crates,
which is a dependency task, not a release blocker. The entry records
which crates require which version so the resolution is visible.

- `base64` (0.22.1, 0.23.1) — Transitive: async-openai and reqwest 0.12 use 0.22; hyper-util and reqwest 0.13 use 0.23. Resolve by moving the tree to one reqwest line.
- `bitflags` (1.3.2, 2.13.2) — Transitive: most of the tree uses 2.x; 1.3.2 is required by an older crate in the graph. Resolve by updating that crate.
- `cpufeatures` (0.2.17, 0.3.1) — Transitive: sha2 uses 0.2, chacha20 uses 0.3. Resolve by updating sha2/chacha20.
- `darling` (0.20.11, 0.24.1) — Transitive (proc-macro): derive_builder_core uses 0.20, instability uses 0.24.
- `darling_core` (0.20.11, 0.24.1) — Transitive; companion to darling.
- `darling_macro` (0.20.11, 0.24.1) — Transitive; companion to darling.
- `getrandom` (0.2.17, 0.3.4, 0.4.3) — Transitive: ring uses 0.2, async-openai/rand_core use 0.3, jobserver/quinn-proto/rand/tempfile/uuid use 0.4. Three versions from the crypto/rand stack.
- `nix` (0.29.0, 0.32.0) — Transitive: termwiz uses 0.29, mac_address uses 0.32.
- `r_efi` (5.3.0, 6.0.0) — Transitive via getrandom; UEFI-only, not linked on the musl target.
- `rand` (0.8.8, 0.9.5, 0.10.4) — Transitive: phf_generator uses 0.8, async-openai uses 0.9, quinn-proto uses 0.10.
- `rand_core` (0.6.4, 0.9.5, 0.10.1) — Transitive: rand 0.8 uses 0.6, rand 0.9 uses 0.9, rand 0.10 uses 0.10.
- `reqwest` (0.12.28, 0.13.5) — defter-core pins 0.12 directly; async-openai requires 0.13. The one duplicate with a direct-dep side. Resolve by updating async-openai to a version using reqwest 0.12, or by dropping the direct reqwest dep and using async-openai's client.
- `syn` (1.0.109, 2.0.119, 3.0.10) — Transitive (proc-macro): legacy derive macros use 1.x, most use 2.x, clap_derive uses 3.x. Three majors from the derive-macro stack.
- `thiserror` (1.0.69, 2.0.21) — Transitive: filedescriptor uses 1.x; defter-core, async-openai, ratatui-core, quinn use 2.x.
- `thiserror_impl` (1.0.69, 2.0.21) — Transitive; companion to thiserror.
- `wasm_streams` (0.4.2, 0.5.0) — Transitive via reqwest; WASM-only, not linked on the musl target.
- `windows_link` (0.2.1, 0.101.0) — Transitive; Windows-only, not linked on the musl target.
- `windows_sys` (0.52.0, 0.61.2, 0.101.0) — Transitive; Windows-only, not linked on the musl target.
- `winnow` (0.7.15, 1.0.5) — Transitive: toml uses 0.7, toml_parser uses 1.0.

## B2c — refused subsystem stacks

No refused stack is LINKED in this release. The gate fails if one ever
is, unless a slice genuinely needs it and an entry is added here.

Recorded (in the lock, not linked — no justification needed, and none
given, so that linking one in future still fails the gate): `quinn`
(QUIC) is resolved in the lock via reqwest's optional http3 feature,
which is never enabled (the workspace pins reqwest with
`default-features = false` and no http3), so it has no compiled
artefact and contributes nothing to the binary.

Dual-backend note (see the B2a `ring` entry): both `ring` and `aws-lc`
are linked — rustls uses aws-lc by default, rustls-webpki pulls ring.
That is two crypto backends, not a refused stack, but it is the same
shape of duplication B2 guards against; the follow-up is to consolidate
on one backend.
