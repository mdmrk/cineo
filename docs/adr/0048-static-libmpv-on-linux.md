# 0048. libmpv linked statically into the Linux release

- Status: Accepted
- Date: 2026-12-08
- Amends: 0014 (the Linux release no longer uses the system libmpv)
- Amended: 2026-12-08, by the owner. Every Linux build links libmpv, so
  `cargo build` is the only step: `crates/cineo-player/build.rs` builds it
  with Meson, and the `static-libmpv` feature and
  `scripts/build-libmpv-linux.sh` are gone. The Implib.so shims are gone
  too: the system libraries are linked normally, and Cineo does not start
  if one is missing. Windows and macOS build libmpv the same way; the
  prebuilt DLL (0027) and dylibs (0035) are gone.

## Context
Linux was the only platform where the user had to install mpv. The owner
asked for a self-contained Linux build (2026-12-08). ADR-0014 kept the
system libmpv because bundling was expected to fail on glibc, Mesa and
VA-API differences (INFERRED then). A prototype on Arch, 2026-12-08:

- VERIFIED: mpv 0.42.0, FFmpeg 9.1, libass, libplacebo, dav1d and OpenSSL
  link into the `cineo` executable, which then needs only `libc`, `libm`,
  `libgcc_s` and the loader.
- VERIFIED: a test program with the same libraries decoded H.264 with
  VA-API on an AMD GPU, played through PulseAudio and ALSA, and drew
  subtitles with the system's fonts.
- VERIFIED: Cineo draws through mpv's OpenGL render API, so mpv's X11,
  Wayland and Vulkan outputs are not needed.
- VERIFIED: a generated shim aborts the process when its library is
  missing, so Cineo must look first.

## Options considered
1. Keep the system libmpv and let `install.sh` offer to install it.
2. Embed a `libmpv.so` and write it to the cache, as on Windows.
3. Link libmpv and FFmpeg statically.
4. Flatpak.

## Decision
- Option 3, for the Linux release only, behind the `static-libmpv` feature.
  A plain `cargo build` still loads the system libmpv and needs no C
  libraries.
- `scripts/build-libmpv-linux.sh` builds one `libmpv.a` from pinned,
  hash-checked sources. Only the `mpv_*` functions Cineo calls are global
  in it, apart from a few of libstdc++'s unique constants, so its OpenSSL
  and zlib cannot clash with other code.
- Libraries tied to the user's drivers and settings stay the system's:
  PulseAudio, ALSA, EGL, VA-API and fontconfig. Implib.so generates shims
  that load them on first use. Cineo checks which exist and turns off what
  needs a missing one. FFmpeg loads NVIDIA's driver itself.
- VA-API opens the DRM render node of the window's EGL display, on both
  Wayland and X11.
- The built-in libmpv has no PipeWire output, so it plays through ALSA,
  then `pulse` (`embedded::system`), with `pulse-latency-hacks=no`. With
  mpv's default (`yes`) on PipeWire 1.6's PulseAudio server, mpv dropped
  12 frames in 20 s of 23.976 fps video and 767 of 60 fps, against 0 and 0
  with `no`. With `no`, libpulse interpolates the clock and corrects it at
  most every 1.5 s: after each seek or pause mpv flushes the stream, the
  audio clock jumped by 10 to 15 ms at those corrections, and mpv dropped
  7 frames of 60 fps video after a seek and 9 after a pause; `pulse-buffer`
  from 20 to 50 ms still dropped up to 630. ALSA, which reaches PipeWire
  through its ALSA plugin, dropped 0 with and without a seek (VERIFIED in
  Cineo's window on Arch with an AMD GPU, PipeWire 1.6 with pipewire-alsa,
  2026-12-13; `alsa_plays_first_so_seeks_and_pauses_do_not_drop_video_frames`).
- mpv verifies TLS certificates (its default with FFmpeg 9) against the
  distro's CA bundle.
- mpv is built with `-Dgpl=false` and FFmpeg without GPL, version3 or
  nonfree code: LGPL-2.1-or-later. Anyone can relink from Cineo's public
  source with their own `libmpv.a`, and a `libmpv.so.2` next to the
  executable is used instead of the built-in one (LGPL-2.1 §6; INFERRED,
  not legal advice).

## Consequences
- Nothing to install on Linux. The executable grows by about 45 MB.
- Security fixes in FFmpeg, OpenSSL, libass and the others reach Linux
  users only through a Cineo release, as on the other platforms.
- The built-in FFmpeg has no libxml2 (DASH manifests), and mpv has no
  native PipeWire or JACK output; PipeWire is reached through its
  PulseAudio or ALSA interface.

## Rejected alternatives
- Option 1: still a system dependency.
- Option 2: a second file on disk, and its symbols share the process with
  the system libraries Mesa loads.
- Option 4: another release channel; it can be added later.
