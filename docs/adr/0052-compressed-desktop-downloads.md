# 0052. Compressed desktop downloads

- Status: Accepted
- Date: 2026-12-11
- Amends: 0040 and 0041 (what the in-app update downloads)

## Context
The owner asked on 2026-12-11 to serve compressed release files and
unpack them when installing or updating.

Facts (2026-12-11, v1.13.0):
- The desktop executables are released uncompressed:
  `cineo-x86_64-linux` is 76 MiB and `cineo-x86_64-windows.exe` 54 MiB
  (VERIFIED: release assets).
- gzip -9 makes them 31 and 23 MiB, zstd -19 25 and 19, xz -9 23 and 17
  (VERIFIED: measured on the v1.13.0 files).
- `flate2` 1.1.11, the newest, with its pure-Rust `miniz_oxide` backend is
  already in `Cargo.lock` through reqwest's `gzip` feature (VERIFIED:
  `Cargo.lock`, crates.io). No xz or zstd decoder is.
- `gzip` is part of every Linux base system; PowerShell 5.1 on Windows has
  `System.IO.Compression.GZipStream` (INFERRED: both are standard parts of
  their systems).
- Installed copies up to v1.13.0 update by downloading
  `cineo-x86_64-linux` or `cineo-x86_64-windows.exe` from the newest
  release and checking its line in `SHA256SUMS` (VERIFIED:
  `crates/cineo-core/src/app/release.rs`).
- The APKs are ZIP files already, and F-Droid compares them byte for byte
  (ADR-0037).

## Options considered
1. **gzip, beside the uncompressed files.** About 60% smaller; no new
   crate or tool. Old copies keep updating.
2. **xz or zstd.** 8 to 6 MiB smaller than gzip, but a new decoder crate,
   and `xz` or `zstd` may be missing where `install.sh` runs.
3. **gzip only, without the uncompressed files.** Smallest release, but
   every copy up to v1.13.0 could never update itself again, and
   download links to the executables break.

## Decision
Option 1.
- `publish` runs `scripts/release.sh compress dist`, which writes
  `cineo-x86_64-linux.gz` and `cineo-x86_64-windows.exe.gz` with
  `gzip -9 -n` beside the executables. Both are in `SHA256SUMS`.
- The in-app update downloads the `.gz` of its platform, checks it against
  its line in the signed `SHA256SUMS`, and unpacks it with `flate2`
  (`rust_backend` only) before the swap. An archive that does not unpack,
  or unpacks to more than 512 MiB, is not installed.
- `install.sh` and `install.ps1` download and check the `.gz` and unpack it
  with `gzip -dc` and `GZipStream`. A release picked with `CINEO_VERSION`
  that has no `.gz` gets the uncompressed executable as before.
- The APKs, the license zip and the macOS `.dmg` stay as they are.

## Consequences
- An update or install downloads about 60% less.
- Releases carry each desktop executable twice until the uncompressed ones
  are dropped (`docs/TECHNICAL_DEBT.md`).
- `cineo-desktop` depends on `flate2` directly.

## Rejected alternatives
- Option 2: the extra saving does not pay for a new dependency and a tool
  `install.sh` would have to require.
- Option 3: it strands every installed copy up to v1.13.0.
