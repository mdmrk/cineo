<img src="crates/cineo-desktop/assets/brand/icon.png" alt="Cineo logo" width="128">

# Cineo

[![Release](https://img.shields.io/github/v/release/mdmrk/cineo)](https://github.com/mdmrk/cineo/releases/latest)
[![Platforms](https://img.shields.io/badge/platforms-linux%20%7C%20windows%20%7C%20macos%20%7C%20android-blue)](docs/COMPATIBILITY.md#platforms)
[![License](https://img.shields.io/github/license/mdmrk/cineo)](LICENSE)

Cineo is a native media center for Linux, Windows, macOS and Android phones.
It works with Stremio addons and has no account, ads or analytics.

- Plays with mpv: HTTP streams and torrents, subtitles and audio tracks.
- Your Android phone can be the remote control for your computer.
- Optional sync between your devices, end-to-end encrypted and off by default.
- Ships no content: you choose the addons.

[Install](#install) · [Uninstall](#uninstall) · [Build](#build) · [License](#license)

<img src="docs/images/home.png" alt="Cineo home screen with a featured film, continue watching and catalog rows">

<table>
  <tr>
    <td><img src="docs/images/detail.png" alt="A movie page with its HTTP and torrent streams"></td>
    <td><img src="docs/images/player.png" alt="A movie playing with subtitles"></td>
  </tr>
  <tr>
    <td><img src="docs/images/series.png" alt="A series page with its episodes"></td>
    <td><img src="docs/images/subtitles.png" alt="The subtitles menu in the player"></td>
  </tr>
  <tr>
    <td><img src="docs/images/search.png" alt="Search across addons"></td>
    <td><img src="docs/images/catalog.png" alt="A catalog with its genre filter"></td>
  </tr>
</table>

The screenshots show Creative Commons and public domain films; see [Legal](docs/LEGAL.md#screenshots).

<table>
  <tr>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/1.jpg" alt="Cineo home screen on Android"></td>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/2.jpg" alt="A movie page with its streams on Android"></td>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/4.jpg" alt="Search across addons on Android"></td>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/5.jpg" alt="The library on Android"></td>
  </tr>
</table>

## Install

### Linux

```sh
curl -fsSL https://github.com/mdmrk/cineo/releases/latest/download/install.sh | sh
```

Or [`cineo-bin`](https://aur.archlinux.org/packages/cineo-bin) from the AUR.

### Windows

[Installer](https://github.com/mdmrk/cineo/releases/latest/download/cineo-x86_64-windows-setup.exe). It is not signed, so SmartScreen may stop it: **More info** → **Run anyway**.

### Android

[`cineo-arm64-android.apk`](https://github.com/mdmrk/cineo/releases/latest/download/cineo-arm64-android.apk), or [`cineo-arm32-android.apk`](https://github.com/mdmrk/cineo/releases/latest/download/cineo-arm32-android.apk) for devices that reject it, as many TV boxes do.

### macOS

Builds are paused; the last is `cineo-universal-macos.dmg` in [v1.12.10](https://github.com/mdmrk/cineo/releases/tag/v1.12.10). It is not notarized: allow it in System Settings → Privacy & Security.

## Uninstall

On Linux:

```sh
curl -fsSL https://github.com/mdmrk/cineo/releases/latest/download/install.sh | sh -s -- --uninstall
```

On Windows, if you installed with PowerShell rather than the installer:

```powershell
$env:CINEO_UNINSTALL = 1; irm https://github.com/mdmrk/cineo/releases/latest/download/install.ps1 | iex
```

Your addons and library stay. To remove them, delete `~/.local/state/cineo` and `~/.cache/cineo` (Linux), `%LOCALAPPDATA%\Cineo` (Windows), or `~/Library/Application Support/Cineo` and `~/Library/Caches/Cineo` (macOS).

## Build

```sh
cargo build --release
```

The first build downloads and compiles libmpv, which takes several minutes. Besides Rust it needs git, Python 3 and:

| System | Packages |
| --- | --- |
| Arch | `base-devel nasm hwdata libpulse alsa-lib libglvnd libva fontconfig` |
| Debian, Ubuntu | `build-essential nasm python3-venv hwdata pkg-config libpulse-dev libasound2-dev libegl-dev libva-dev libfontconfig-dev` |
| macOS (untested) | Xcode, and `nasm pkgconf` from Homebrew |
| Windows (untested) | Visual Studio with C++, LLVM and NASM, both in `PATH` |

See [Development](docs/DEVELOPMENT.md) and [Architecture](docs/ARCHITECTURE.md).

## License

[MIT](LICENSE). Not affiliated with Stremio.
