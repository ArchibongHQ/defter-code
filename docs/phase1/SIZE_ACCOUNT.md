# DefterCode size account (release gate, plan §8.3 B3)

Published with every release. The section table must add up to the binary size (within 1%%); the provenance estimate below is a pre-LTO upper bound and does not have to add up.

Binary: `target/x86_64-unknown-linux-musl/release/defter`
Installed binary size: 10627136 B (10.13 MB)

Download archive size(s) — for comparison only; the size gate is measured on the INSTALLED binary, never the download archive:
- `defter-cli-x86_64-unknown-linux-musl.tar.xz`: 3644392 B (3.48 MB)
- `defter-driver-x86_64-unknown-linux-musl.tar.xz`: 2755120 B (2.63 MB)
- `defter-tui-x86_64-unknown-linux-musl.tar.xz`: 482192 B (0.46 MB)
- `source.tar.gz`: 339220 B (0.32 MB)

## ELF section table

| Section | Bytes | % of binary |
|---|---|---|
| `.text` | 7071928 | 66.55% |
| `.rodata` | 1684012 | 15.85% |
| `.eh_frame` | 775592 | 7.30% |
| `.rela.dyn` | 535200 | 5.04% |
| `.data.rel.ro` | 373688 | 3.52% |
| `.eh_frame_hdr` | 131348 | 1.24% |
| `.data` | 36976 | 0.35% |
| `.bss` | 25152 | 0.24% |
| `.gcc_except_table` | 6844 | 0.06% |
| `.got` | 3616 | 0.03% |
| `.tbss` | 384 | 0.00% |
| `.dynamic` | 384 | 0.00% |
| `.tdata` | 208 | 0.00% |
| `.comment` | 107 | 0.00% |
| `.plt` | 80 | 0.00% |
| `.note.gnu.build-id` | 36 | 0.00% |
| `.plt.got` | 32 | 0.00% |
| `.gnu.hash` | 28 | 0.00% |
| `.dynsym` | 24 | 0.00% |
| `.fini_array` | 24 | 0.00% |
| `.init_array` | 16 | 0.00% |
| `.init` | 3 | 0.00% |
| `.fini` | 3 | 0.00% |
| `.dynstr` | 1 | 0.00% |

File-backed sections: 10620150 B; headers + padding: 6986 B; reconciled within 1%: True.

Unwind tables (.eh_frame + .eh_frame_hdr): 906940 B (8.53%) — Peter's decision (plan §9.2 item 10); the default is to keep backtraces.

Static-PIE relocations (.rela.dyn): 535200 B (5.04%) — accepted cost of the hardening (plan §8.3 B7); do not optimise it away.
