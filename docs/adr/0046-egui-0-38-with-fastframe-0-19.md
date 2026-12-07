# 0046. egui 0.38 with fastframe v0.19.0

- Status: Accepted
- Date: 2026-12-06
- Amends: 0042 (the egui version), 0045 (the fastframe tag)
- Amended by: 0047 (fastframe v0.20.0)

## Context
The owner asked to update every dependency to its latest version
(2026-12-06). Research, 2026-12-06:

- VERIFIED: fastframe tagged v0.19.0 at
  `f90acaa23b41f928b700d18d07e6cc9b6ea40ecd` (2026-12-05). It pins egui and
  eframe 0.38.0 and still uses zbus 5.19.
- VERIFIED: the newest eframe and egui_kittest are 0.38.0, and the newest
  zbus is 6.6.0.
- VERIFIED: its release notes list what an app must change. For the crates
  Cineo uses: `fastframe_power::Event` and `fastframe_now_playing::Command`
  are `#[non_exhaustive]`, and `fastframe_fonts::system::Fallback` has no
  `y_offset_factor`, because egui 0.38 puts every fallback face on the
  primary face's baseline.
- VERIFIED by building: egui 0.38 makes `ColorImage`'s fields private;
  `resolution()` and `pixels()` read them, and `size()` is deprecated.
- VERIFIED: `fastframe-now-playing` moved to `mpris-server` 0.11.0, which
  uses zbus 6, and to `souvlaki` 0.9.3. `accesskit_unix`, under egui 0.38,
  still uses zbus 5.19.
- VERIFIED: the licenses of the crates Cineo uses are unchanged
  (`fastframe-fonts` is still `MIT AND OFL-1.1`, the rest MIT), and
  `cargo deny check` passes.
- UNKNOWN: how fallback fonts sit on the line without Cineo's per-font
  offset, on a real desktop.

## Options considered
1. Stay on egui 0.37.0 and fastframe v0.18.0.
2. Move to egui 0.38.0 and every fastframe crate to `tag = "v0.19.0"`.

## Decision
- `eframe` and `egui_kittest` are 0.38.0, and every fastframe crate comes
  from git at `tag = "v0.19.0"`.
- Cineo no longer sets a vertical offset for installed fallback fonts.
- Cineo's own `zbus` stays on 5.x, the major version `accesskit_unix`
  uses.

## Consequences
- Two zbus versions build on Linux: 5.19 for accessibility and the screen
  keep-awake, 6.6 for MPRIS through `mpris-server`.
- DEVELOPMENT.md names v0.19.0, egui 0.38.0, `mpris-server` 0.11.0 and
  `souvlaki` 0.9.3.

## Rejected alternatives
- Option 1: the owner asked for the latest versions.
- zbus 6 for Cineo's own keep-awake: a third reason to build both would
  not remove either, since `accesskit_unix` keeps zbus 5.
