# 0049. Android TV and Google TV

- Status: Accepted
- Date: 2026-12-08
- Amended by: 0050 (32-bit ARM)
- Amends: 0029 ("Android TV is left for later")

## Context
The owner asked on 2026-12-08 to start an Android TV version, knowing that
there is no TV or box to test it on.

- ADR-0028 chose Compose partly because it covers Android TV. `cineo-core`,
  the IO crates and `cineo-android` do not depend on touch (VERIFIED:
  source).
- The phone UI does: the player needs taps, and a series lists its streams
  below all its episodes (VERIFIED: source).
- Many TV devices run a 32-bit Android even on a 64-bit chip (INFERRED).
- HEVC 10-bit falls back to software on the one phone we tested
  (`docs/TECHNICAL_DEBT.md`). How mpv handles 4K, HDR and 5.1 sound on a TV
  device is UNKNOWN.

## Options considered
1. The same APK, which picks a TV UI at start. One build, one release file.
2. A second app or Gradle flavor. Smaller APKs, but a second release file,
   signature check and F-Droid recipe.
3. The phone UI with a TV launcher entry. Least code, but the player cannot
   be used with a remote.

## Decision
Option 1.
- The manifest adds a `LEANBACK_LAUNCHER` entry and a banner, and requires
  neither leanback, a touchscreen nor a camera.
- `isTv` decides from the UI mode or the leanback feature. A TV gets its own
  navigation, home page, detail page and player keys. Search, Catalog,
  Library, Addons and Settings are the phone's pages with a focus ring.
- Plain Compose with our own focus ring; no `androidx.tv` dependency.
- Leaving the app on a TV pauses the video, whatever "on leave" says,
  and there is no picture-in-picture.
- The player stays mpv with the phone's options, and the APK stays
  arm64-v8a, until someone can test on a device.

## Consequences
- Android TV is listed as experimental and untested until it has been seen
  on a device.
- A change to the phone's home, detail or player has to be checked against
  the TV version too.
- Direct MediaCodec output or Media3 for 4K and HDR needs its own ADR, with
  measurements from a device.

## Rejected alternatives
- Option 2: more to release and maintain for the same Rust code.
- Option 3: not usable with a remote.
- Adding armeabi-v7a now: it doubles the libmpv build and nothing could
  check the result.
