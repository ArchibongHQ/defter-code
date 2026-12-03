# Do Not Repeat — mistakes other harnesses made (DefterCode)

**Source:** updates audit `~/workspace/scratch/deftercode-updates-audit-2026-12-03/UPDATES_AUDIT.md`
§7 (window 3 Sep – 3 Dec 2026, 12 tracks), consolidated from all tracks' §4 sections.
Written 3 December 2026 (WAT).

**What this is.** Every row is a mistake another coding harness made, the date it
happened, and the DefterCode rule it becomes. It is a checklist for every
future slice: before building, read the rows that touch your area and check
the work does not repeat them. A row is never deleted — if a mistake recurs
in DefterCode itself, add a row for it with the date and the fix.

**Cross-references.** `P1-xx` = updates-audit Phase 1 entries (§7E of
`DEFERRED_FEATURES.md`). `DF-x.xx` = entries in `DEFERRED_FEATURES.md`.
`Q5` = updates audit §9 open question 5 (content-filter retry vs
fail-immediately) — unresolved; do not change C16 silently either way.
`M42` = the audit's shorthand for the security-advisory + dated-changelog
rule (see M-02/M-22).

## The 24 rows

| # | Mistake (harness, date) | What happened / what they did | DefterCode rule |
|---|---|---|---|
| M-01 | Default-on telemetry reading other tools' sign-in files (T3, Mar 2026–v0.1.12) | Analytics read Codex/Claude sign-in files and hashed account IDs with unsalted SHA-256. No prompts leaked per independent captures; reads stopped in v0.1.12, telemetry still default-on. | No telemetry by default, ever. A setting that is read must be honoured. Also recorded as DF-6.14 / T3 R1 (negative lesson, never to be repeated). |
| M-02 | Security fix shipped with no advisory and no CVE requested (OpenCode, 28 Sep 2026) | CVE-2026-119025, MCP-OAuth RCE, fixed in 1.18.33 as a refactor. Users had no way to know they were exposed. | Every security fix gets a short advisory (what, which versions, what to do). Dated changelog entries. |
| M-03 | Whole-repo upload incl. `.env` (Grok, Jul 2026) | Full Git history + unredacted `.env` uploaded to a GCS bucket; opt-out didn't stop it; server-side kill-switch 12–13 Jul; no post-mortem, no affected-user count ever disclosed. | Uploads are explicit and scoped; opt-out must actually stop the behaviour; a post-mortem with an affected-user count is owed, not optional. |
| M-04 | Marketplace trojan extension (Cursor, 29 Oct 2026) | Malicious extension served ~11h, up to 5,000 users; vendor key exposed; unredacted credentials in non-Privacy-Mode training traces. | No marketplace in DefterCode (updates-audit R-11, DF-6.36). Any extension source is verified (git-ref pinning, P1-34) and untrusted until approved. |
| M-05 | Sandboxed Bash auto-approved; sandbox escape on worktree creation; env-prefix permission bypass (Claude Code, 2.1.319–2.1.325) | Containment was treated as consent until 2.1.325; a crafted env prefix bypassed permission checks; worktree creation escaped the sandbox. | P1-01, P1-02. Containment ≠ consent, from day one — not as a fix after shipping. |
| M-06 | MCP OAuth refresh-token leak on redirect; MCP credentials forwarded across origins (Claude 2.1.321; Antigravity 14/17 Nov) | Tokens leaked via redirect handling. | P1-15. Credential-shaped values are memory-only with placeholders in storage; redirects never carry credentials. |
| M-07 | Three High session-import advisories (Goose/ACP, 1.61.1) | Forged tool approvals, recipe template injection on ACP load, desktop `.env` loading. | P1-33. Imports drop approvals and never re-render templates or load cwd `.env`. |
| M-08 | Overpatch/Heapjack; prompt-injection CI escape (Codex, 20 Aug fix / 15 Sep disclosure; 11 Nov) | Supply-chain / CI prompt injection escapes. | CI is a trust boundary: untrusted input never executes in CI; advisories are published with dates, not buried. |
| M-09 | Release built from the wrong commit; silent fallback to stale data (Hermes v0.22.1; v0.23.1) | Sessions from v0.22.1 undeletable in v0.22.2; a pulled plugin still looked installable. | Release pipeline asserts the tested artefact, receipt, channel, hold-back. A stale catalogue must look stale, never live. |
| M-10 | Config reset to defaults on read error — twice, in different code paths (Claude 2.1.329, 2.1.335) | The same bug class fixed twice because the first fix covered one call site, not the invariant. | P1-10. Fix the invariant at one enforcement point, not per call site; the regression test names both failure paths. |
| M-11 | Memory ON by default, flipped OFF the next day; usage data ON by default (Kiro, 19–20 Oct; Crew 0.13.0) | Defaults that had to be reversed within a day. | Defaults are decided deliberately and recorded; a default that ships and reverses within a day means the default was never reviewed. No telemetry/memory default-on. |
| M-12 | Headless runs exiting 0 on denial; fail-open exit codes (Antigravity, standing; Kiro headless-approval flaw 2.34.0) | A denied or failed headless run reported success. | P1-14. Exit codes are a contract; a non-zero exit never accompanies a success report. |
| M-13 | Cross-user token flaw fixed with no advisory (Antigravity 1.4.7, 24 Oct) | Security fix with no CVE/advisory. | M-02. Same rule. |
| M-14 | Admin-blocked "Always allow" restored mid-turn; Auto mode made the default (Antigravity 30 Nov; 12 Nov) | A governance decision undone by the running session; a permissive default shipped silently. | A deny is terminal (P1-04); defaults are restrictive. A running session never re-opens a decision an admin closed. |
| M-15 | Undisclosed 4× quota multiplier; silent model removals breaking pinned sessions (Antigravity 28–30 Nov) | Pricing/behaviour changes surfaced by users, not by the vendor. | Usage and model changes are announced where the model is picked; a pinned session never breaks silently. |
| M-16 | ACP compaction silently dropping standing instructions (Antigravity, #2037/#1509) | Instructions summarized away at ~510K tokens; the client was not told. | Compaction reports what it dropped; standing instructions are pinned across it or the client is told they are gone. |
| M-17 | Install telemetry shipped then removed entirely (Pi v1.7.0, 27 Nov) | Endpoint, setting, and env var all deleted — the feature should never have shipped. | No telemetry by default (M-01). If a telemetry feature is removed, remove the whole surface, not just the switch. |
| M-18 | Unverified installer; breaking churn in every release (fx, window) | Installer performs no checksum/signature verification; every release carries breaking changes. **Negative lesson:** never ship an installer that does not verify what it installs. | P1-31. Verified updates (SHA-256 before install); breaking changes are versioned and announced, never smuggled into patch releases. |
| M-19 | Config files are privilege (Kiro CVE-2026-95985, 24 Sep; CVE family) | Approval must precede the write; config writes were the attack surface. | P1-06. Config files are a protected class that always asks. |
| M-20 | Git filter-program hijack; email display-name spoofing (Hermes, #130661; v0.21.6) | A repo's own git config could hijack automatic git calls. | Never honour a repo's own git filter programs in automatic git calls. |
| M-21 | Regressions shipped with no stable patch cut; release-notes pipeline shipping its own failure as the notes (Codex 0.163.0; 0.157.1) | The process that reports releases was itself broken. | The release pipeline is tested like a feature; a broken release process stops releases, it does not ship through them. |
| M-22 | Dateless changelog; no security advisories; changelog lag (Muse Code, standing; Grok, 4 weeks stale Oct–Nov) | Users could not tell when anything shipped or whether they were exposed. | Dated entries; advisories for security fixes; the changelog is part of the release, not an afterthought. |
| M-23 | Content-filter retry vs fail-immediately (fx 0.0.18 vs DefterCode C16) | fx resends a blocked reply up to 3× before asking; DefterCode fails the step immediately. | Unresolved tension — audit §9 Q5. Do not change C16 silently either way; Peter decides. |
| M-24 | Stale catalogue / stale changelog presenting as current (Hermes v0.23.1; Grok Oct–Nov) | A pulled plugin looked installable; 22 versions shipped while the changelog sat at 1.0.70. | M-09. Stale data must look stale. The changelog ships with the release. |

## The 5 cross-cutting lessons (patterns, not incidents)

1. **Fix the invariant, not the instance** (M-10, M-05). Every fix in
   this audit that recurred was fixed at one call site the first time.
2. **A default is a decision.** Every default-on reversal in the window
   (telemetry, memory, Auto mode, Full Access, daemon auto-start) was a
   default that had never been reviewed as a decision. DefterCode's
   defaults are restrictive and recorded.
3. **Silence is the failure mode.** The worst items are not the bugs but
   the silences: no advisory (M-02, M-13), no post-mortem (M-03), a
   stale changelog (M-22, M-24), a catalogue that looks live (M-09),
   instructions dropped without telling the client (M-16), a headless
   run exiting 0 on denial (M-12). Every DefterCode surface must say
   what happened, including when it failed.
4. **Config files are privilege** (M-19, M-20, M-06). Every attack
   surface in the window that mattered ran through a config file, a
   redirect, or a repo-supplied program. P1-05/P1-06 are the answer.
5. **The release pipeline is a feature** (M-09, M-21, M-22). Wrong
   commit, stale catalogue, dateless changelog, self-reporting failure
   — all release-process failures, all shipped to users.
