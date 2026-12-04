# Security advisories (plan §8.4, gate G-01)

Every security fix ships with a dated advisory in this file, or the
release does not ship. The release gate
(`scripts/rea-release-gate.py`, `check_security_advisory`) enforces
it: the log must exist, every entry must carry a valid `Date:`
(YYYY-MM-DD, never a placeholder), and every security-marked commit
(`[security]` in the commit subject) must have a dated advisory
entry naming it (by short commit hash).

Entry format:

```text
## <id> — <short title>

Date: YYYY-MM-DD
Fix: <short commit hash> — <one-line description of the fix>
Impact: <who is affected, what the fix changes>
```

No security fix has been recorded yet. The first one adds an entry
in the format above, in the same change as the fix.
