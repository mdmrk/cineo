# 0055. fastframe v0.21.0 and one zbus 5

- Status: Accepted
- Date: 2026-12-29
- Amends: 0047 (the fastframe tag)

## Context
The owner asked to update the dependencies, without compiling
(2026-12-29). Research, 2026-12-29:

- VERIFIED: fastframe tagged v0.21.0 at
  `120848a0d656e4f2876699fab1437411d8c3cd71` (2026-12-28). Its release
  notes name one change an app must make, a font argument to
  `fastframe_emoji::prewarm`, which Cineo does not call. egui and eframe
  stay where 0.19.0 put them.
- VERIFIED: `fastframe-now-playing` goes back to `mpris-server` 0.10, on
  zbus 5. Its authors report that zbus 6 cannot connect through the
  `xdg-dbus-proxy` 0.1.5 that Flatpak uses on Ubuntu 24.04 and Linux
  Mint 22.
- VERIFIED: the newest zbus is 6.10.0, and `accesskit_unix` still uses
  zbus 5.
- VERIFIED by reading its source: zbus 5.19.2 has `zbus::block_on`, with
  the `tokio` feature fastframe also turns on.
- VERIFIED: `cargo deny check` passes on the new lockfile.
- INFERRED: Cineo builds and behaves as before. Nothing was compiled for
  this decision.

## Options considered
1. fastframe v0.21.0, with Cineo's own zbus on 6.10.0.
2. fastframe v0.21.0, with Cineo's own zbus on 5.19.2.

## Decision
- Option 2: every fastframe crate comes from git at `tag = "v0.21.0"`, and
  `zbus` is 5.19.2 with the `tokio` feature.

## Consequences
- One zbus version is in the lockfile.
- DEVELOPMENT.md names v0.21.0, `mpris-server` 0.10.0 and zbus 5.19.2.

## Rejected alternatives
- Option 1: only Cineo's keep-awake would use zbus 6, so two versions would
  build.
