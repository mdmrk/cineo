<img src="crates/cineo-desktop/assets/brand/icon.png" alt="Cineo logo" width="128">

# Cineo

[![Release](https://img.shields.io/github/v/release/mdmrk/cineo)](https://github.com/mdmrk/cineo/releases/latest)
[![Platforms](https://img.shields.io/badge/platforms-linux%20%7C%20windows%20%7C%20macos%20%7C%20android-blue)](docs/COMPATIBILITY.md#platforms)
[![License](https://img.shields.io/github/license/mdmrk/cineo)](LICENSE)

A fast, native media center for Linux, Windows, macOS and Android phones.
It works with Stremio addons. No account, no ads, no analytics.

- Plays with mpv: HTTP streams and torrents, subtitles and audio tracks.
- Your Android phone can be the remote control for your computer.
- Optional sync between your devices, end-to-end encrypted and off by default.
- Ships no content: you choose the addons.

[Install](#install) · [Uninstall](#uninstall) · [Build](#build) · [Architecture](#architecture) · [License](#license)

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

**Linux**

Run this in a terminal:

```sh
curl -fsSL https://github.com/mdmrk/cineo/releases/latest/download/install.sh | sh
```

**Windows**

1. Download [`cineo-x86_64-windows-setup.exe`](https://github.com/mdmrk/cineo/releases/latest/download/cineo-x86_64-windows-setup.exe).
2. Open it. If Windows warns you, because the installer is not signed, click **More info** and then **Run anyway**.

Or run this in PowerShell:

```powershell
irm https://github.com/mdmrk/cineo/releases/latest/download/install.ps1 | iex
```

**macOS**

macOS builds are paused; [v1.12.10](https://github.com/mdmrk/cineo/releases/tag/v1.12.10) is the last release with one.

1. Download `cineo-universal-macos.dmg` from [v1.12.10](https://github.com/mdmrk/cineo/releases/tag/v1.12.10).
2. Open it and drag Cineo to Applications.
3. Open Cineo. macOS blocks it the first time, because the app is not notarized.
4. Go to System Settings → Privacy & Security and click **Open Anyway**.

**Android**

1. Download `cineo-arm64-android.apk` from the [latest release](https://github.com/mdmrk/cineo/releases/latest). If your device says it is not compatible, as many TV devices do, use `cineo-arm32-android.apk`.
2. Open it and tap Install.

## Uninstall

**Linux**

1. Open a terminal.
2. Run:

   ```sh
   curl -fsSL https://github.com/mdmrk/cineo/releases/latest/download/install.sh | sh -s -- --uninstall
   ```

**Windows**

Remove Cineo in Settings → Apps. If you installed it with PowerShell, run this in PowerShell instead:

```powershell
$env:CINEO_UNINSTALL = 1; irm https://github.com/mdmrk/cineo/releases/latest/download/install.ps1 | iex
```

**macOS**

1. Quit Cineo.
2. Drag Cineo from Applications to the Trash.

**Android**

1. Long-press the Cineo icon.
2. Tap Uninstall. This also removes its data.

On the desktop, your addons and library are kept. To remove them too, delete:

| Platform | Folders |
| --- | --- |
| Linux | `~/.local/state/cineo`, `~/.cache/cineo` |
| Windows | `%LOCALAPPDATA%\Cineo` |
| macOS | `~/Library/Application Support/Cineo`, `~/Library/Caches/Cineo` |

## Build

```sh
cargo build --release
```

The executable is `target/release/cineo`, with libmpv inside. The first build
downloads and compiles libmpv, which takes several minutes; later builds
reuse it. Besides Rust it needs git, Python 3 and:

| System | Packages |
| --- | --- |
| Arch | `base-devel nasm hwdata libpulse alsa-lib libglvnd libva fontconfig` |
| Debian, Ubuntu | `build-essential nasm python3-venv hwdata pkg-config libpulse-dev libasound2-dev libegl-dev libva-dev libfontconfig-dev` |
| macOS (untested) | Xcode, and `nasm pkgconf` from Homebrew |
| Windows (untested) | Visual Studio with C++, LLVM and NASM, both in `PATH` |

See [Development](docs/DEVELOPMENT.md).

## Architecture

![Cineo architecture: shells, IO crates and cineo-core](docs/images/architecture.svg)

See [Architecture](docs/ARCHITECTURE.md).

## License

[MIT](LICENSE). Not affiliated with Stremio.
