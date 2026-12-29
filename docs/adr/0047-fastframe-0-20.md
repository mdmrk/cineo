# 0047. fastframe v0.20.0

- Status: Accepted
- Date: 2026-12-07
- Amends: 0046 (the fastframe tag)
- Amended by: 0055 (fastframe v0.21.0)

## Context
The owner asked to update the dependencies, without compiling
(2026-12-07). Research, 2026-12-07:

- VERIFIED: fastframe tagged v0.20.0 at
  `f142683166d072838277c8502e83786d492c00b2` (2026-12-07). Its release
  notes say an app on 0.19.0 needs no change, and that egui and eframe
  stay where 0.19.0 put them.
- VERIFIED: between the two tags, no source file or manifest changed in
  the fastframe crates Cineo depends on directly. `fastframe-desktop`,
  which `fastframe-now-playing` brings in, only gains `is_kde()`;
  `is_gnome()` behaves as before.
- INFERRED: Cineo builds and behaves as before. Nothing was compiled for
  this decision.

## Options considered
1. Stay on fastframe v0.19.0.
2. Move every fastframe crate to `tag = "v0.20.0"`.

## Decision
- Every fastframe crate comes from git at `tag = "v0.20.0"`.
- egui, eframe and zbus stay where ADR-0046 put them.

## Consequences
- DEVELOPMENT.md names v0.20.0.

## Rejected alternatives
- Option 1: the owner asked for the update, and later ones are easier to
  review from the newest tag.
