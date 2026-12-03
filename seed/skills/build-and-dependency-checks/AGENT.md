---
name: build-and-dependency-checks
description: Keep builds green and dependencies safe
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# build-and-dependency-checks

## Purpose
Keep the build reproducible and the dependency set known, reviewed, and free of avoidable risk.

## When to use
Adding or updating a dependency, setting up a build, or investigating a build or audit failure.

## Procedure
1. Before adding a dependency, check whether the standard library or existing dependencies already solve the problem. A new dependency is a new maintenance burden.
2. Record why the dependency is needed, what version is pinned, and what it is used for.
3. After adding or updating, run the full check set: format, lint, build, tests, and the dependency audit. All of them must be green before the change lands.
4. Read the audit output rather than assuming it is clean. For each finding, decide: update, replace, or record a reasoned exception with an expiry.
5. Keep the lock file committed and review lock-file changes as part of the change, not as noise to wave through.
6. For release builds, verify the artefact: it builds from a clean checkout, its size is recorded, and it contains no secret, credential, or unexpected embedded file.

## Rules
- Never add a dependency from an unverified source, and never pin to a moving target (such as a branch tip) for a release.
- Never silence an audit finding without a written reason and an expiry.
- Never commit a lock file that does not match the manifests.
- Do not upgrade many dependencies at once; upgrade one, run the checks, then move on.

## Check before finishing
- Format, lint, build, tests, and audit are all green.
- The lock file is committed and matches the manifests.
- Every new dependency has a recorded reason.
