# Legal and provenance

**This is not legal advice.** It records how the project manages licensing
and provenance risks. Where a question matters, consult a qualified lawyer.
Statements below reflect the maintainers' understanding as of 2026-10-06.

## Our code
- Cineo's own code is licensed under the **MIT license** (`LICENSE`).
- Contributions are accepted under the same terms (inbound = outbound;
  docs/DEVELOPMENT.md).
- Cineo is an **independent implementation**. No code is copied from Stremio
  repositories. If code is ever adapted from an open-source project, record it
  under *Adapted code* below **before** merging.

## Public protocol compatibility
- Cineo implements the client side of the addon protocol described in the
  public, MIT-licensed `stremio-addon-sdk` documentation.
- We studied the behavior of the MIT-licensed `stremio-core` and reimplemented
  it. Each such behavior is labelled VERIFIED-REF in
  [ADDON_PROTOCOL.md](ADDON_PROTOCOL.md).
- Implementing a documented protocol for interoperability is a common
  practice. We avoid private, undocumented APIs (ADR-0007).

## Reference projects and their licenses (studied, not copied)

| Project | License (as found) | How we use it |
|---------|--------------------|---------------|
| Stremio/stremio-addon-sdk (docs) | MIT | Protocol specification |
| Stremio/stremio-core | MIT | Behavior reference; architectural ideas |
| Stremio/stremio-web | GPL-2.0 | Architectural ideas only; **no code, assets or styles** |
| Stremio/stremio-shell-ng | **No license file found** (all rights reserved by default) | Architectural ideas only; **no code** |
| boykopovar/AnyPS5 | GPL-2.0 | Repository/process ideas only |
| crmne/spotifast | MIT | macOS packaging layout (`.app`, `Info.plist`, `.icns` with `sips`/`iconutil`, ad-hoc signing); our scripts are written anew (ADR-0035) |

## Third-party crates
- Dependencies are permissively licensed and MIT-compatible (Apache-2.0
  dependencies are fine to use; their notices must ship with binaries), and checked by `cargo deny`
  (`.cargo/deny.toml`). Extending the license allowlist requires a note here.
  Current allowlist (2026-10-06): MIT, MIT-0, Apache-2.0 (incl. LLVM
  exception), BSD-2/3-Clause, ISC, Zlib, 0BSD, Unicode-3.0, Unlicense,
  CC0-1.0 (CDLA-Permissive-2.0 removed 2026-11-20: no dependency uses it).
  `cargo deny` checks the `x86_64-unknown-linux-gnu`,
  `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`, `x86_64-apple-darwin`,
  `aarch64-linux-android` and `armv7-linux-androideabi` dependency graphs.
- One crate-scoped exception (2026-10-06): `option-ext` 0.2.0 is
  MPL-2.0. It reaches the tree through `librqbit-core` → `directories` →
  `dirs-sys` (ADR-0012), and since 2026-11-12 also through
  `fastframe-dirs` → `directories` (ADR-0034). It cannot be removed without
  forking librqbit. MPL-2.0 is copyleft per file: we use it unmodified, so the
  obligation is to ship its notice and point to its source. The exception
  in `.cargo/deny.toml` covers only this crate; MPL-2.0 is not on the general
  allowlist.
- Crate-scoped exceptions for UniFFI (2026-11-03, ADR-0028): `uniffi`,
  `uniffi_bindgen`, `uniffi_core`, `uniffi_internal_macros`,
  `uniffi_macros`, `uniffi_meta`, `uniffi_parse_rs`, `uniffi_pipeline`
  and `uniffi_udl` 0.33.0 are MPL-2.0. `cineo-android` uses them, unmodified, to bind Rust
  to Kotlin; `uniffi_bindgen` and `uniffi_udl` only run at build time.
  The same MPL-2.0 terms apply as for `option-ext`: ship the notice and
  point to the source. The Kotlin that `uniffi-bindgen` writes is
  generated from our crate and is built into the app.
- Crate-scoped exception for MPRIS (2026-11-08, ADR-0031): `mpris-server`
  0.11.0 is MPL-2.0. It reaches the Linux desktop build through
  `fastframe-now-playing` (MIT), unmodified. The same MPL-2.0 terms apply as
  for `option-ext`: ship the notice and point to the source.
- Crate-scoped exception for fonts (2026-11-08, ADR-0033): `fastframe-fonts`
  0.19.0 is `MIT AND OFL-1.1`, the OFL covering the Inter font in its
  source. Cineo builds it without the `inter` feature, so that font is not
  in the binary.
- Crate-scoped exceptions for the Windows clipboard (2026-11-08, ADR-0033,
  ADR-0042): `clipboard-win` 5.5.0 and `error-code` 3.4.0 are BSL-1.0.
  eframe builds the clipboard, through `arboard`, with its `clipboard`
  feature. BSL-1.0 asks for no
  notice in binary distributions.

## Android app dependencies
The Android app (`android/`, ADR-0028) also uses Gradle dependencies,
which `cargo deny` does not see (VERIFIED: their POMs or crate manifests,
2026-11-03):
- AndroidX Compose (BOM 2026.12.00), `activity-compose` 1.13.1 and
  `lifecycle-runtime-compose` 2.11.1: Apache-2.0.
- `kotlinx-coroutines-android` 1.11.0: Apache-2.0.
- The sync QR scanner (ADR-0043, VERIFIED: their POMs on Maven Central and
  Google Maven, 2026-11-27): CameraX 1.7.0 (`camera-camera2`,
  `camera-lifecycle`, `camera-view`) and the AndroidX and Media3 libraries
  it pulls in, `com.google.zxing:core` 3.5.4, Dagger 2.59, Guava
  33.3.1-android with `failureaccess`, `jsr305` 3.0.2,
  `j2objc-annotations` 3.0.0, `auto-value-annotations` 1.6.3,
  `javax.inject` 1, `jakarta.inject-api` 2.0.1 and `atomicfu` 0.28.0:
  Apache-2.0. `checker-qual` 3.43.0: MIT.
- JNA 5.19.1, needed by the UniFFI Kotlin code: Apache-2.0 or
  LGPL-2.1-or-later, used under Apache-2.0.
- The Kotlin half of `rustls-platform-verifier`, copied unchanged into
  `android/rustls-platform-verifier` from upstream commit `2885f2fff6`
  (2026-11-16, ADR-0037): `AndroidManifest.xml`, `CertificateVerifier.kt`
  and `network_security_config.xml`. Its crate
  `rustls-platform-verifier-android` 0.2.0 is MIT or Apache-2.0, and both
  license texts are in that folder (VERIFIED: the upstream repository at
  that commit).
- JUnit 4.13.2 (EPL-1.0) and its dependency Hamcrest Core 1.3
  (BSD-3-Clause), for the Kotlin unit tests only (`testImplementation`,
  2026-11-04: their POMs on Maven Central). They are not in the APK.
- Robolectric 4.18.1 (MIT) and Compose's `ui-test-junit4` (Apache-2.0), for
  the Kotlin unit tests only (`testImplementation`, 2026-12-08: POMs of the
  main ones). They are not in the APK. They pull in Apache-2.0 libraries,
  ASM (BSD-3-Clause), ICU4J (Unicode-3.0), Bouncy Castle (its own MIT-style
  license) and `javax.annotation-api` (CDDL or GPL-2.0 with the classpath
  exception).
- `android_logger` 0.15.1 and `log` 0.4.34 (MIT or Apache-2.0) send Rust logs to logcat on Android.
- The Android app packages the libmpv build below, and every release
  ships it in `cineo-arm64-android.apk` (ADR-0029) and
  `cineo-arm32-android.apk` (ADR-0050).
  `scripts/build-libmpv-android.sh` builds it (2026-11-03, ADR-0028), from the sources
  pinned in `scripts/libmpv-android.env`: mpv 0.42.0 with `-Dgpl=false`
  and FFmpeg 9.1 without `--enable-gpl`, `--enable-version3` or
  `--enable-nonfree`, so both are LGPL-2.1-or-later (VERIFIED with FFmpeg
  8.1.3: `libavutil` reports "LGPL version 2.1 or later" and mpv's
  `HAVE_GPL` is 0; INFERRED for 9.1, which has not been built yet; the
  build script still stops on those flags). FFmpeg uses OpenSSL 3.5.9 (Apache-2.0) for HTTPS: FFmpeg's
  `configure` puts mbedTLS, not OpenSSL, on its version3 list. It also
  links dav1d 1.5.5 (BSD-2-Clause); mpv links libass 0.17.5 (ISC),
  freetype 2.15.0 (FTL), fribidi 1.0.18 (LGPL-2.1-or-later), harfbuzz
  15.2.0 (MIT), libplacebo 7.387.0 (LGPL-2.1-or-later, with the OpenGL
  loader glad generates, MIT and Apache-2.0 for the Khronos specifications,
  and the fast_float headers, MIT; VERIFIED 2026-11-17 in its
  `src/meson.build` and the glad templates) and the NDK's
  static libc++ (Apache-2.0 with LLVM exception). The archive carries
  each license text and the source list. The OpenSSL, dav1d, libass,
  fribidi and harfbuzz hashes match the ones those projects publish;
  FFmpeg, mpv and freetype publish none, so their hashes were taken from
  the first download.
- SQLite is compiled into the binary (`rusqlite` with `bundled`). SQLite
  is in the public domain; no notice is required.
- Our libmpv bindings are written from mpv's ISC-licensed headers
  (`client.h`, `render.h`, `render_gl.h`, copyright the mpv developers); no
  mpv code is copied. We do not use the LGPL `libmpv2` crates.
- The Linux, Windows and macOS builds link libmpv statically (ADR-0048),
  built by `crates/cineo-player/build.rs` without GPL, version3 or nonfree
  code, so mpv and FFmpeg are LGPL-2.1-or-later. The script names every
  source and the few changes made to them. Besides the Android libraries
  above it links zlib 1.3.2 (Zlib), libdrm 2.4.134 and libdisplay-info 0.4.0
  (MIT, Linux), uchardet 0.0.8 (MPL-1.1, GPL-2.0 or LGPL-2.1), NVIDIA's
  codec headers 13.0.19.1 (MIT), win-iconv 0.0.9 (public domain, Windows)
  and GCC's libstdc++ (GPL-3.0 with the Runtime Library Exception, Linux).
  `cineo-licenses.zip`, and `Contents/Resources/licenses` on macOS, carry
  their texts and `libmpv.md`, with the sources and how to relink or replace
  libmpv (LGPL-2.1 §6; INFERRED, not legal advice).
- The Android release (ADR-0029) carries `libmpv.so` and FFmpeg's
  libraries, unmodified, as separate shared libraries in
  `lib/arm64-v8a/` or `lib/armeabi-v7a/` of the APK, loaded at runtime (LGPL-2.1 §6(b)). The
  release does not carry their source (amended 2026-11-05): `libmpv.md`
  names each pinned upstream source with its URL and SHA-256, libplacebo
  by commit, and `scripts/build-libmpv-android.sh` with its `.env` at the
  release's tag, which downloads and checks them. Whether that meets §4
  is INFERRED, not legal advice. The APK carries their
  license texts and `libmpv.md` in `assets/licenses/` (the versions, each
  `.so`'s SHA-256 and how to replace them), and the app shows them under
  Settings, About. To use another build, a user replaces the `.so` files
  in the APK, aligns it with `zipalign` and signs it with their own key
  with `apksigner`; Android then needs our copy uninstalled first.
  LGPL-2.1, unlike version 3, does not require that a modified copy keeps
  our signature (INFERRED from the license text, not legal advice).

## Bundled assets
Fonts embedded in `cineo-desktop` (`crates/cineo-desktop/assets/fonts/`),
unmodified and not sold on their own, as the OFL requires. Each license
text ships next to its files and must accompany binary distributions: in
`cineo-licenses.zip` next to the executable in every release, which
`install.sh` copies to `$XDG_DATA_HOME/doc/cineo`.
Added 2026-10-07.

Cineo's logo, app icon and loading animation
(`crates/cineo-desktop/assets/brand/`) are the project's own artwork,
supplied by the owner on 2026-10-07 (logo updated and animation added
2026-10-08) and covered by the repository license.
The Android launcher icon (`android/app/src/main/res/mipmap-*/`) is the
same logo, resized onto the icon's background color (2026-11-04). The
Android app also carries the logo and the loading animation layers,
unmodified, in `android/app/src/main/res/drawable-nodpi/` (2026-11-04).

| Font | Files | Source | License |
|------|-------|--------|---------|
| Inter 4.1 (The Inter Project Authors) | `Inter-Regular.ttf`, `Inter-SemiBold.ttf` | <https://github.com/rsms/inter/releases/tag/v4.1> | SIL OFL 1.1 (`Inter-OFL.txt`) |
| Tabler Icons (Paweł Kuna), via the `iconflow` crate | `tabler-regular.ttf`, `tabler-filled.ttf` (inside the crate) | <https://github.com/tabler/tabler-icons> | MIT (notice in iconflow's `THIRD_PARTY_LICENSES_FONTS.md`) |
| DM Serif Display (Colophon Foundry; Adobe Source heritage) | `DMSerifDisplay-Regular.ttf` | <https://github.com/google/fonts/tree/main/ofl/dmserifdisplay> | SIL OFL 1.1 (`DMSerifDisplay-OFL.txt`) |
| egui's default fonts, via the `epaint_default_fonts` crate (fallbacks behind ours) | Ubuntu-Light, Hack, Noto Emoji, emoji-icon-font (inside the crate) | <https://github.com/emilk/egui/tree/master/crates/epaint_default_fonts> | Ubuntu Font Licence 1.0, SIL OFL 1.1, MIT (texts inside the crate); crate-scoped exception in `.cargo/deny.toml` (2026-10-07) |

The Android app embeds the same Inter and Tabler font files, unmodified,
in `android/app/src/main/res/font/`, and carries their license texts in
`android/app/src/main/assets/licenses/` (`Inter-OFL.txt`, and
`Tabler-MIT.txt` copied from iconflow's `THIRD_PARTY_LICENSES_FONTS.md`).
Added 2026-11-04.

The notification icons in `android/app/src/main/res/drawable/media_*.xml`
are the outlines of thirteen glyphs of those Tabler fonts, converted to
Android vector drawables and centered horizontally; the same MIT notice
covers them. Added 2026-11-14.

The landing page (`docs/site/`) serves a Latin subset of the same Inter 4.1
fonts as WOFF2 in `docs/site/fonts/` (SIL OFL 1.1; Inter reserves no font
name), and draws its arrow and close buttons with the `chevron-left`,
`chevron-right` and `x` outline icons of Tabler Icons v3.58.0
(<https://github.com/tabler/tabler-icons>, MIT), their SVG paths copied
unmodified into `docs/site/index.html`. Added 2026-12-13.

The architecture diagram (`docs/images/architecture.svg`) draws eighteen
outline icons of Tabler Icons (<https://github.com/tabler/tabler-icons>,
MIT), their SVG paths copied unmodified from the `main` branch: `cpu`,
`puzzle`, `stack-2`, `books`, `refresh`, `device-remote`,
`device-desktop`, `device-mobile`, `world`, `magnet`, `player-play`,
`database`, `plug-connected`, `cloud-lock`, `wifi`, `affiliate`,
`device-tv` and `file-database`. Added 2026-12-19.

The store screenshots (`fastlane/metadata/android/en-US/images/phoneScreenshots/`)
were taken on 2026-12-13 with Cineo 1.13.3 on the owner's phone, with the
same local addon and films as the desktop screenshots (see *Screenshots*
below).

## Screenshots
The desktop screenshots in `docs/images/` and the store screenshots were taken on 2026-12-13 with
Cineo 1.13.3 and a throwaway profile. They show only a throwaway local
addon, not committed, that served the films below with posters, frames and
subtitles fetched from Wikimedia Commons and the Internet Archive. Each
file's licence was read from the Commons or Internet Archive API when it was
fetched; a public domain mark there is taken as stated, not checked again.
The synopses are our own.

| Film | Directed by | Licences of the images shown | Poster source |
|------|-------------|------------------------------|---------------|
| Sprite Fright (2021) | Matthew Luhn, Hjalti Hjálmarsson | CC BY 4.0 | [poster](https://commons.wikimedia.org/wiki/File:Sprite_Fright-movie_poster.jpg) |
| Charge (2022) | Hjalti Hjálmarsson | CC BY 4.0 | [poster](https://commons.wikimedia.org/wiki/File:Charge-movie_poster.jpg) |
| Coffee Run (2020) | Hjalti Hjálmarsson | CC BY 4.0 | [poster](https://commons.wikimedia.org/wiki/File:Coffee_Run-movie_poster.png) |
| Spring (2019) | Andy Goralczyk | CC BY 4.0 | [poster](https://commons.wikimedia.org/wiki/File:Spring2019PillarPosterBlender.jpg) |
| Cosmos Laundromat (2015) | Mathieu Auvray | CC BY 4.0, CC BY-SA 3.0 | [poster](https://commons.wikimedia.org/wiki/File:CosmosLaundromatPoster.jpg) |
| Tears of Steel (2012) | Ian Hubert | CC BY 3.0 | [poster](https://commons.wikimedia.org/wiki/File:Tos-poster.png) |
| Sintel (2010) | Colin Levy | CC BY 3.0 | [poster](https://commons.wikimedia.org/wiki/File:Sintel_poster.jpg) |
| Big Buck Bunny (2008) | Sacha Goedegebure | CC BY 3.0 | [poster](https://commons.wikimedia.org/wiki/File:Big_buck_bunny_poster_big.jpg) |
| Elephants Dream (2006) | Bassam Kurdali | CC BY 2.5, CC BY 4.0 | [poster](https://commons.wikimedia.org/wiki/File:ElephantsDreamPoster.jpg) |
| Caminandes (2013–2016) | Pablo Vazquez | CC BY 3.0, CC BY 4.0 | [poster](https://commons.wikimedia.org/wiki/File:Blender_Foundation_-_Caminandes_-_Episode_3_-_Llamigos_-_Cover_thumbnail.png) |
| His Girl Friday (1940) | Howard Hawks | Public domain | [poster](https://commons.wikimedia.org/wiki/File:His_Girl_Friday_(1940_poster)_crop.jpg) |
| Charade (1963) | Stanley Donen | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Charade_(1963_poster).jpg) |
| The General (1926) | Clyde Bruckman, Buster Keaton | Public domain | [poster](https://commons.wikimedia.org/wiki/File:The_General_(1926)_-_Movie_Poster_2.png) |
| The Kid (1921) | Charlie Chaplin | Public domain | [poster](https://commons.wikimedia.org/wiki/File:The_Kid_(1921)_poster.jpg) |
| Sherlock Jr. (1924) | Buster Keaton | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Sherlock_jr_poster.jpg) |
| Safety Last! (1923) | Fred C. Newmeyer, Sam Taylor | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Safety_last_poster.jpg) |
| Meet John Doe (1941) | Frank Capra | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Poster_-_Meet_John_Doe_01.jpg) |
| Nanook of the North (1922) | Robert J. Flaherty | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Nanook_of_the_north.jpg) |
| The Cabinet of Dr. Caligari (1920) | Robert Wiene | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Das_Cabinet_des_Dr._Caligari.JPG) |
| Night of the Living Dead (1968) | George A. Romero | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Night_Of_The_Living_Dead_(1968)_-_Poster.jpg) |
| Detour (1945) | Edgar G. Ulmer | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Detour_(poster).jpg) |
| The Hitch-Hiker (1953) | Ida Lupino | Public domain | [poster](https://commons.wikimedia.org/wiki/File:The_Hitch-Hiker_(1953_poster).jpeg) |
| The Stranger (1946) | Orson Welles | Public domain | [poster](https://commons.wikimedia.org/wiki/File:The_Stranger_(1946_film_poster).jpg) |
| D.O.A. (1950) | Rudolph Maté | Public domain | [poster](https://commons.wikimedia.org/wiki/File:D.O.A._(1950_poster).jpg) |
| Carnival of Souls (1962) | Herk Harvey | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Carnival_of_Souls_(1962_pressbook_cover).jpg) |
| Superman (1941–1942) | Dave Fleischer | Public domain | [poster](https://commons.wikimedia.org/wiki/File:Supermanshorttitle.PNG) |

Frames and episode stills come from the same films on Wikimedia Commons or
the Internet Archive. The Creative Commons films are by the Blender
Foundation and Blender Studio. Subtitles come from Wikimedia Commons'
TimedText pages, written by its volunteers. The
1941–1942 Superman cartoons are in the public domain, but "Superman" is a
trademark of its owner: it appears in the local addon's catalog and in no
committed screenshot. Addon names and logos in the screenshots are made up
for the local addon; no endorsement by the Blender Foundation, Wikimedia or
the Internet Archive is implied.

## Trademarks and branding
- "Stremio" is a name of its respective owner. Cineo is **not affiliated
  with, endorsed by, or sponsored by** Stremio or Smart Code OOD.
- We use the name only descriptively, to state protocol compatibility
  ("works with Stremio-protocol addons"). It is never used as our product
  name, logo or domain, and never implied as an endorsement.
- No Stremio logos, icons, colors, fonts, screenshots or other assets are
  used.
- "Cineo" is the project's name (confirmed 2026-10-06). A trademark search
  has **not** been done.
- Cineo handles the `stremio://` URL scheme for interoperability with
  addon install links and page links that addon sites publish. It does not
  present itself as Stremio. Registration is opt-in from Settings and makes
  Cineo the `xdg-mime` default for both schemes (or the `HKCU` handler on
  Windows); Cineo never takes over the
  scheme without that click.

## User-provided media and external addons
- Cineo ships no content and no content addons. Users choose which addons to
  install. Addons are operated by third parties who are responsible for
  their content.
- Users are responsible for complying with the laws that apply to them and
  to the content they access.
- Cineo will not ship, recommend or default-install addons that provide
  infringing streams. Default or suggested addons, if any, will be
  metadata-only and are reviewed per release.

## Peer-to-peer streaming (ADR-0010)
- Torrent sources make the user's device join BitTorrent swarms. Their IP
  address becomes visible to peers, and they upload data while streaming.
  The legality of the content is the user's and the addon's responsibility.
- Cineo must disclose this before the first P2P stream and offer a setting
  that disables P2P sources entirely. Addons flagged `behaviorHints.p2p` are
  labelled at install time.

## Metadata providers
Metadata (titles, posters, descriptions) comes from addons, which source it
from their providers (for example IMDb-derived data via Cinemeta). Cineo
displays it and keeps library entries locally. It does not redistribute
it.

## Adapted code

`librqbit` (Apache-2.0) is used from the owner's fork with our patch
(ADR-0016). That is a dependency, not code in this repository.

| File(s) | Source | License | Notes |
|---------|--------|---------|-------|

## Fixtures
Test fixtures are written by contributors. See
`tests/addons/README.md` for the provenance rules.
