# Skill Frontmatter Schema — v1.0 FROZEN

**Contract:** `skill-frontmatter` · **Version:** 1.0 · **Frozen:** 2026-12-03 (WAT)
**Status:** FROZEN — see `CONTRACTS.md` for what requires a version bump.
**Source in plan:** §2.7 (skills as files, frontmatter fields, caps, provenance,
copy-and-revise), §3.1 (preference ladder, class-level names, proposed status),
§3.2 (caps), §3.5 (curator lifecycle, archive-not-delete).
**File form:** `skills/<category>/<name>/AGENT.md` — YAML frontmatter block
(`---` … `---`) at the top of the file, then the Markdown body. The DefterCode
skill file is named `AGENT.md` (the DefterCode name); a repo-root `AGENTS.md`
is a different thing (the repo-level instruction file loaded as the middle
prompt tier) — do not invent a third format.

## 1. Frontmatter fields (frozen)

Machine-readable schema: `schemas/skill-frontmatter-v1.json`.

| Field | Type | Required | Rule |
|---|---|---|---|
| `name` | string | yes | MUST match the directory name and the DB `skills.name`: `[a-z0-9][a-z0-9_-]{0,63}`, lower-case only. Class-level names only — never a PR number, error string, codename, or session artefact (`fix-x`, `debug-y`, `audit-z-today` are rejected at write time). |
| `description` | string | yes | **≤ 60 characters**, ≥ 1 char, single line, no leading/trailing whitespace. This is the L0 index line: it is pasted into every prompt, so it must say what the skill is FOR, not what it contains. Over 60 chars → write rejected. |
| `version` | string | yes | SemVer `MAJOR.MINOR.PATCH` (e.g. `1.0.0`). A patch is a wording fix; a minor is a new rule/section; a major is a behaviour change (a rule reversed or removed). Every write through the write API bumps the version (see §3). |
| `origin` | enum | yes | `"user"` \| `"agent"`. Agent-created skills land as `proposed`, never trusted on day one (§1, §3). |
| `status` | enum | yes | `"trusted"` \| `"proposed"` \| `"archived"`. Default on creation: `proposed` for agent-created, `trusted` for user-created or human-reviewed bundled skills. `archived` skills live under `skills/.archive/` (restorable, never deleted). |
| `category` | string | yes | Directory category, same charset as `name`. Default `"general"`. |
| `source` | string | yes | Provenance: where this skill came from. One of: `bundled:<skill-name>` (shipped starter library), `copied:<path>` (copied then revised), `session:<uuid>` (mined/written from a session), `user` (written by Peter directly), `curator` (curator pass). Free-form suffix allowed after the prefix, ≤ 200 chars. |
| `revised_at` | string (date) | no | `YYYY-MM-DD` of the last revision. Required when `source` starts with `copied:` (the copy-and-revise step records its revision date). |
| `revision_note` | string | no | What changed in the last revision, ≤ 500 chars, single paragraph. Required on every agent patch (the fork must say what it changed and why, in one line). |
| `pinned` | boolean | no | Default `false`. Pinned skills are exempt from curator archive/delete and from autonomous patching (`curator lock` sets this; the fork then puts its suggestion in its summary instead). |
| `parent` | string | no | Parent skill name, for skills created by splitting/refining an umbrella skill (evolution ancestry, Phase 2). MUST name an existing skill or be omitted. |
| `supersedes` | string | no | Name of a skill this one replaces (the old one is archived, not deleted). |

**Unknown frontmatter fields → write rejected** (`SKILL_UNKNOWN_FIELD`),
naming the field. Strictness is deliberate: a typo'd field must fail loudly,
not silently drop metadata. (A future minor version may add fields; until
then they are errors, not warnings.)

## 2. Body rules (frozen)

| Rule | Value |
|---|---|
| Body cap | **≤ 15 KB** — 15,360 characters max (code enforces a byte cap for multibyte text as well; the character cap is the contract). A write that would exceed the cap is rejected, not truncated. |
| Body format | Markdown. First line after the frontmatter SHOULD be an `# <Name>` heading; headings after that organise the procedure. |
| Lesson shape | Procedure first. A pitfall is a generalizable rule + one clause of WHY, imperative. No PR/issue numbers, dates, or quoted user text as content. The same lesson twice is ONE rule. No duplicate of what `AGENTS.md` / tool schemas already teach. |
| Do-NOT-capture | Do NOT capture environment-dependent failures (missing binaries, fresh-install errors, unconfigured credentials), negative claims about tools ("X does not work"), transient errors that resolved, one-off task narratives, or unresolved failures (a session that ended without a working method must not be written up as a "reliable workflow"). If a tool failed because of setup state, capture the FIX, never "this tool does not work" as a standalone constraint. |
| Preference ladder | Patch a currently-loaded skill first; then an umbrella skill; then a `references/` / `templates/` / `scripts/` support file; only then create a new class-level skill. The fork must name the existing skill it considered and rejected before creating a new one. |
| L0 index budget | The L0 index (names + descriptions of the whole catalog, ~3k tokens for the full catalog) is enforced at prompt build: if the index would exceed its budget, load only the top-N skills by usage/outcome — never truncate a description silently. |

## 3. Lifecycle and write rules (frozen)

1. **Write path only.** Skills are created/patched/deleted ONLY through the
   skill/memory write API (atomic temp-file + rename, provenance-tagged
   `foreground` vs `background_review`). Never ad-hoc shell mutation.
   Read-before-write is enforced in the tool, not just the prompt.
2. **Version bump on every write:** patch → `PATCH+1`; new section/rule →
   `MINOR+1`, `PATCH=0`; behaviour change → `MAJOR+1`, `MINOR=0`, `PATCH=0`.
   The DB row and the file frontmatter are updated in the same transaction;
   on a mismatch the DB wins and the file is regenerated.
3. **Status transitions (frozen):** `proposed` → `trusted` only by human
   approval (or by the frozen-evaluator gate measuring a better outcome,
   Phase 2 — never by the learning pass itself). `trusted`/`proposed` →
   `archived` by the curator (unused > 30 d; stale > 14 d first) or by a
   human; `archived` → `trusted`/`proposed` by restore only. No transition
   deletes anything: archived skills move to `skills/.archive/`, restorable.
4. **Staleness clock:** unused > 14 d → stale; unused > 30 d → archived.
   Pinned exempt; cron-referenced treated as pinned; never-used skills
   younger than the stale cutoff are never archived (use_count == 0 is
   absence of evidence, not staleness); bundled skills' clock is anchored
   on first sight.
5. **Licence gate (copy-and-revise):** before copying any bundled skill
   text, check that file's licence/frontmatter; rewrite in DefterCode's own
   words where the licence is unclear; keep attribution where it is MIT and
   the text is kept. Never copy a skill whose licence is unknown. The
   `source` field records the outcome of that check.
6. **Delete guard:** background deletes are refused for pinned, external,
   protected built-in, hub-installed, and bundled skills; only
   curator-owned sediment may be deleted — and even then the file is
   archived first.

## 4. Example (frozen shape, placeholder content)

```markdown
---
name: git-workflow
description: Branch, commit, and review changes on this box.
version: 1.0.0
origin: user
status: trusted
category: general
source: bundled:git-workflow
revised_at: 2026-12-03
revision_note: Initial bundled version, reviewed for this box.
pinned: false
---

# Git workflow

...procedure, in DefterCode's own words...
```

## 5. What is deliberately NOT frozen here

- The bundled starter library's actual contents (slice 0.4, seed artefact
  v1 — human-approved; this contract freezes only the *shape* each skill
  in it must have).
- The frozen-evaluator gate that promotes `proposed` → `trusted` on
  measured outcome (Phase 2, slice 2.2).
- L1/L2 progressive-disclosure reference-file conventions beyond the
  `references/` / `templates/` / `scripts/` directory names in §2.
