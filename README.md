<div align="center">

<img src="crates/cineo-desktop/assets/brand/icon.png" alt="Cineo logo" width="128">

# Cineo

Your Stremio addons, in a native media center.<br>
Free. No account, ads or analytics.

[![Release](https://img.shields.io/github/v/release/mdmrk/cineo)](https://github.com/mdmrk/cineo/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/mdmrk/cineo/total)](https://github.com/mdmrk/cineo/releases)
[![License](https://img.shields.io/github/license/mdmrk/cineo)](LICENSE)

[![Linux](https://img.shields.io/badge/Linux-install-blue?logo=linux&logoColor=white)](#linux)
[![AUR](https://img.shields.io/aur/version/cineo-bin?logo=archlinux&logoColor=white&label=AUR)](https://aur.archlinux.org/packages/cineo-bin)
[![Windows](https://img.shields.io/badge/Windows-installer-blue)](https://github.com/mdmrk/cineo/releases/latest/download/cineo-x86_64-windows-setup.exe)
[![Android](https://img.shields.io/badge/Android-APK-blue?logo=android&logoColor=white)](https://github.com/mdmrk/cineo/releases/latest/download/cineo-arm64-android.apk)
[![GitHub](https://img.shields.io/badge/GitHub-releases-blue?logo=github)](https://github.com/mdmrk/cineo/releases/latest)
[![Obtainium](https://img.shields.io/badge/Obtainium-add-blue?logo=obtainium&logoColor=white)](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/mdmrk/cineo)

<img src="docs/images/home.png" alt="Cineo home screen with a featured film, continue watching and catalog rows">

</div>

## Features

- All streams on one page, HTTP and torrent.
- Plays with mpv, torrents included.
- Your Android phone is the remote for your computer.
- Encrypted sync, off until you pair.
- Any Stremio addon.

## Screenshots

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

<table>
  <tr>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/1.jpg" alt="Cineo home screen on Android"></td>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/2.jpg" alt="A movie page with its streams on Android"></td>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/4.jpg" alt="Search across addons on Android"></td>
    <td><img src="fastlane/metadata/android/en-US/images/phoneScreenshots/5.jpg" alt="The library on Android"></td>
  </tr>
</table>

Films: Creative Commons or public domain ([credits](docs/LEGAL.md#screenshots)).

## Install

### Linux

```sh
curl -fsSL https://github.com/mdmrk/cineo/releases/latest/download/install.sh | sh
```

Arch: [`cineo-bin`](https://aur.archlinux.org/packages/cineo-bin) on the AUR.

### Windows

Run the [installer](https://github.com/mdmrk/cineo/releases/latest/download/cineo-x86_64-windows-setup.exe). If SmartScreen stops it: **More info** → **Run anyway**.

### Android

Get the [APK](https://github.com/mdmrk/cineo/releases/latest/download/cineo-arm64-android.apk). If it won't install (common on TV boxes), use the [32-bit APK](https://github.com/mdmrk/cineo/releases/latest/download/cineo-arm32-android.apk).

### macOS

Open the [disk image](https://github.com/mdmrk/cineo/releases/latest/download/cineo-universal-macos.dmg) and drag Cineo to Applications. It isn't notarized: allow it in System Settings → Privacy & Security. Nobody has tried it on a Mac yet.

## Uninstall

Linux:

```sh
curl -fsSL https://github.com/mdmrk/cineo/releases/latest/download/install.sh | sh -s -- --uninstall
```

Windows, if you installed with PowerShell:

```powershell
$env:CINEO_UNINSTALL = 1; irm https://github.com/mdmrk/cineo/releases/latest/download/install.ps1 | iex
```

Your addons and library stay. To delete them too:

- Linux: `~/.local/state/cineo` and `~/.cache/cineo`
- Windows: `%LOCALAPPDATA%\Cineo`
- macOS: `~/Library/Application Support/Cineo` and `~/Library/Caches/Cineo`

## Architecture

<img src="docs/images/architecture.svg" alt="Cineo architecture: the apps send actions to cineo-core and get effects back, then carry them out through the IO crates, which talk to addons, the sync server, the phone remote, BitTorrent peers, the screen and the SQLite file">

Details in [Architecture](docs/ARCHITECTURE.md).

## Build

```sh
cargo build --release
```

The first build compiles libmpv. It takes several minutes. You need Rust, git, Python 3 and:

| System | Packages |
| --- | --- |
| Arch | `base-devel nasm hwdata libpulse alsa-lib libglvnd libva fontconfig` |
| Debian, Ubuntu | `build-essential nasm python3-venv hwdata pkg-config libpulse-dev libasound2-dev libegl-dev libva-dev libfontconfig-dev` |
| macOS (untested) | Xcode, and `nasm pkgconf` from Homebrew |
| Windows (untested) | Visual Studio with C++, LLVM and NASM, both in `PATH` |

See [Development](docs/DEVELOPMENT.md) and [Architecture](docs/ARCHITECTURE.md).

## License

[MIT](LICENSE). Not affiliated with Stremio.
