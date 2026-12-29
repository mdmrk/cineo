# 0056. macOS builds paused

- Status: Accepted
- Date: 2026-12-29
- Amends: 0035 (CI and releases)

## Context
`publish` needs every `check` and `build` job. VERIFIED: on 2026-12-28 and
2026-12-29 GitHub cancelled the macOS jobs after 15 minutes without a
runner ("The job was not acquired by Runner of type hosted"), as on
2026-12-08 and 2026-12-10, so v1.13.7 could not go out. Nobody has run the
app on a Mac. The owner asked to drop the macOS builds and every mention of
them, and may bring them back later (2026-12-29).

## Options considered
1. Keep them and re-run the cancelled jobs until GitHub has a runner.
2. Let a release go out without the `.dmg` when its job is cancelled.
3. Stop building, testing and offering macOS, and keep its code.
4. The same, and delete its code.

## Decision
Option 3. CI, the release files, the README and the website leave macOS
out, and `cargo deny` no longer checks its graphs. The
`cfg(target_os = "macos")` code, `scripts/package.sh macos` and
`scripts/macos/` stay.

## Consequences
- Releases need only Linux and Windows runners.
- The macOS code can break unnoticed (TECHNICAL_DEBT.md).
- To bring it back, revert the commit that adds this ADR and fix what no
  longer builds.

## Rejected alternatives
- Option 1: the wait has no known end.
- Option 2: `releases/latest/download/` links would break in some releases.
- Option 4: it would make the return harder.
