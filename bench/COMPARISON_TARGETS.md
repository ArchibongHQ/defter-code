# Comparison targets (recorded as data, not code)

The benchmark compares DefterCode against two reference harnesses
(plan section 7, decision recorded 3 Dec 2026). Their names appear in
this note and in `harness_commands.json` (configuration data) only.
The runner code loads harness ids generically and hard-codes no
upstream name. No upstream code, prompts, or strings are in this
harness — clean-room rule (plan section 1.3).

| Harness | Pinned version (plan §7.1 rule 5) | Status on this box, 3 Dec 2026 |
|---|---|---|
| OpenCode | **v2.4.4** | Installed: `~/workspace/tools/opencode/opencode`, `--version` v2.4.4, 255 MB on disk, cold load 0.554 s / warm 0.25–0.28 s (install agent, verified). Official release tarball, checksum verified. |
| Hermes Agent | **v0.23.6** | Source-only distribution (zero binary assets in the v0.23.6 release). How it is invoked on this box must be confirmed before the first real run — see `harness_commands.json`. |

Re-verify both versions at benchmark time; if a newer stable exists,
record the newer one (plan §7.1 rule 5) and update this note.

## Free-model note (verified 3 Dec 2026, live Zen catalog check)

The free model `muse-spark-1.3-contributor-free` NO LONGER EXISTS in
the Zen catalog. The catalog lists 108 models, 9 free
(mimo-v2.6-flash, deepseek-v4.1-flash, iceman, flint-40b,
nemotron-3.5-super-vl, jev-1.13, nemotron-3.5-lightning, hy4-flash,
seaglass-alpha), zero Muse free. `muse-spark-1.3` exists but is paid
($1.25/1M input, $4.25/1M output — same as Meta Model API Spark).

Consequence for this benchmark: free-tier models are excluded by
rule (plan §7.1 rule 3) and the runner refuses them. The benchmark
model is a parameter (`--model`); the recommended value is
`muse-spark-1.3` via the Meta Model API (plan §9.2 decision 2,
undecided until Peter supplies a key — decision 1). No key exists,
no key is created, bought, or entered by this harness.
