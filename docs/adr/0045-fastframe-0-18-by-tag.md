# 0045. fastframe v0.18.0 by tag

- Status: Accepted
- Date: 2026-11-29
- Amends: 0042 (fastframe by tag, not by commit)
- Amended by: 0046 (fastframe v0.19.0)

## Context
ADR-0042 took fastframe from its `main` branch at commit
`a7dc9bdb12319515c2bbb194054974b304deb36d`, because no tag built against
egui 0.37. The owner asked to update fastframe to 0.18.0 (2026-11-29).
Research, 2026-11-29:

- VERIFIED: fastframe tagged v0.18.0 at
  `86f5438403e81f5f84c7fab8331d59a27210c571` (2026-11-29). It is a
  descendant of `a7dc9bd`, and pins egui and eframe 0.37.0 and zbus 5.19.
- VERIFIED: its release notes say an app on egui 0.37 needs no other
  change, and between `a7dc9bd` and the tag the public API of the crates
  Cineo uses only gains items: `Logging::max_file_size` (`fastframe-log`),
  and `TOUCHPAD_SCALE_ENV` and `Scrolling::set_touchpad_scale`
  (`fastframe-scroll`).
- VERIFIED: the licenses of the crates Cineo uses are unchanged
  (`fastframe-fonts` is still `MIT AND OFL-1.1`, the rest MIT).
- VERIFIED: `cargo metadata --locked` accepts the lockfile, and only the
  fastframe entries changed in it.
- INFERRED: the one change Cineo's users can see is that on Linux the
  `FASTFRAME_TOUCHPAD_SCALE` variable now sets how far touchpad scrolling
  goes. Cineo's own `cineo.log` is not written by `fastframe-log`, so its
  new 10 MiB cap does not apply to it.

## Options considered
1. Stay on commit `a7dc9bd`.
2. Move every fastframe crate to `tag = "v0.18.0"`.

## Decision
- Every fastframe crate comes from git at `tag = "v0.18.0"`, one tag for
  all of them, as ADR-0031 asked.
- egui, eframe and zbus stay where ADR-0042 put them.

## Consequences
- ADR-0042's consequence "a commit is not a release" no longer holds:
  updating fastframe means moving to a newer tag.
- DEVELOPMENT.md and LEGAL.md name v0.18.0.

## Rejected alternatives
- Option 1: the owner asked for 0.18.0, and a tag is a release with notes,
  which ADR-0031 prefers to a commit.
