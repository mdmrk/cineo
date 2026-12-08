# 0050. Android for 32-bit ARM

- Status: Accepted
- Date: 2026-12-08
- Amends: 0029 (arm64-v8a only), 0049 (the same for TV)

## Context
- Many TV devices run a 32-bit Android even on a 64-bit chip (INFERRED), and
  the arm64-v8a APK does not install there.
- ADR-0029 left out other ABIs because each one builds libmpv again and
  there was no device to test on. The Redmi 9 also runs `armeabi-v7a` apps
  (VERIFIED: `ro.product.cpu.abilist`).
- `cineo-android` passes clippy for `armv7-linux-androideabi` (VERIFIED,
  2026-12-08).
- A 32-bit debug build ran on the Redmi 9 as `app_process32` (VERIFIED,
  2026-12-08). A 1080p H.264 video played over HTTP. A 6.1 GB torrent file
  from a local seeder played, also after a jump to 3:00:00 of 3:20:01, past
  the 4 GB offset, with mediacodec and no dropped frames. The process used
  about 500 MB (PSS) and 1.9 GB of address space.
- Software decoding speed, 4K, long sessions and devices with 1 or 2 GB of
  memory are UNKNOWN.

## Options considered
1. A second APK, `cineo-arm32-android.apk`. The arm64 APK and the F-Droid
   recipe stay as they are, but a user has to pick a file.
2. One APK with both ABIs. One file, but about twice the size for everyone,
   and F-Droid builds libmpv twice.

## Decision
Option 1.
- `scripts/build-libmpv-android.sh` takes the ABI, and Gradle's
  `cineo.abi` property picks it. Both default to `arm64-v8a`.
- Each APK holds one ABI, with the same application id, version and key.
- CI runs `build (android, <abi>)` for each ABI with the same signing and
  checks, and every release and prerelease carries both APKs. F-Droid gets
  arm64-v8a only.

## Consequences
- CI builds and caches libmpv once per ABI.
- The 32-bit libraries have 4 KB LOAD alignment, so
  `scripts/package.sh` asks for 16 KB on arm64-v8a only.
- A 32-bit process has at most 4 GB of address space, and TV sticks often
  have 1 or 2 GB of memory (INFERRED).
