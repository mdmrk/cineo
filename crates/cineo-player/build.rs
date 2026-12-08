//! Builds libmpv and the libraries it needs with Meson and links them into the
//! executable, on Linux, Windows and macOS. Android has its own build
//! (`scripts/build-libmpv-android.sh`). Everything happens in
//! `target/libmpv/<target>`, which every profile shares; the result is kept
//! there until this file changes.

use std::error::Error;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// The Linux libraries that stay the system's: pkg-config package and link name.
const LINUX: &[(&str, &str)] = &[
    ("libpulse", "pulse"),
    ("alsa", "asound"),
    ("egl", "EGL"),
    ("libva", "va"),
    ("libva-drm", "va-drm"),
    ("fontconfig", "fontconfig"),
];

const WINDOWS: &[&str] = &[
    "advapi32", "avrt", "bcrypt", "crypt32", "dwmapi", "dxguid", "dwrite", "gdi32", "imm32",
    "ncrypt", "ntdll", "ole32", "oleaut32", "pathcch", "secur32", "shcore", "shell32", "shlwapi",
    "strmiids", "user32", "uuid", "uxtheme", "version", "winmm", "ws2_32",
];

const MACOS: &[&str] = &[
    "ApplicationServices",
    "AudioToolbox",
    "AudioUnit",
    "Cocoa",
    "CoreAudio",
    "CoreFoundation",
    "CoreMedia",
    "CoreServices",
    "CoreText",
    "CoreVideo",
    "IOKit",
    "IOSurface",
    "OpenGL",
    "QuartzCore",
    "Security",
    "VideoToolbox",
];

/// The pinned sources, as Meson wrap files: name and contents.
const SOURCES: &[(&str, &str)] = &[
    (
        "mpv",
        "\
[wrap-file]
directory = mpv-0.42.0
source_url = https://github.com/mpv-player/mpv/archive/refs/tags/v0.42.0.tar.gz
source_filename = mpv-0.42.0.tar.gz
source_hash = bcfebbfa2b65a6d88dc97ea18117831072373e38b5785a2afb874ed4df5070dd
[provide]
dependency_names = mpv
",
    ),
    (
        "ffmpeg",
        "\
[wrap-git]
url = https://gitlab.freedesktop.org/gstreamer/meson-ports/ffmpeg.git
revision = 7bf528d53d51e54ffa1682d5e0655b53cceea8f5
depth = 1
[provide]
dependency_names = libavcodec, libavfilter, libavformat, libavutil, libswresample, libswscale
",
    ),
    (
        "libplacebo",
        "\
[wrap-git]
url = https://code.videolan.org/videolan/libplacebo.git
revision = 275f7dea27924cdd34ab2e6c20e448b6bc4fab65
depth = 1
clone-recursive = true
[provide]
dependency_names = libplacebo
",
    ),
    (
        "libass",
        "\
[wrap-git]
url = https://github.com/libass/libass.git
revision = 4a05d8127f525943ebf45fdc6497c9e665947f0d
depth = 1
[provide]
dependency_names = libass
",
    ),
    (
        "dav1d",
        "\
[wrap-git]
url = https://code.videolan.org/videolan/dav1d.git
revision = 6c7bee685677fd997a431302be4fea8ea4017606
depth = 1
[provide]
dav1d = dav1d_dep
",
    ),
    (
        "openssl",
        "\
[wrap-file]
directory = openssl-3.5.9
source_url = https://github.com/openssl/openssl/releases/download/openssl-3.5.9/openssl-3.5.9.tar.gz
source_filename = openssl-3.5.9.tar.gz
source_hash = 603f5602e2eef00d77fbd429d34dcd5822bb301757a1bc9cdb24c670f1eb859a
source_fallback_url = https://wrapdb.mesonbuild.com/v2/openssl_3.5.9-3/get_source/openssl-3.5.9.tar.gz
patch_filename = openssl_3.5.9-3_patch.zip
patch_url = https://wrapdb.mesonbuild.com/v2/openssl_3.5.9-3/get_patch
patch_hash = bcc897fa68834f391553b7bf5fd19fd5ba7b37a33188b8794abfbea992489cd2
[provide]
dependency_names = libcrypto, libssl, openssl
",
    ),
    (
        "freetype2",
        "\
[wrap-file]
directory = freetype-2.15.0
source_url = https://download.savannah.gnu.org/releases/freetype/freetype-2.15.0.tar.xz
source_fallback_url = https://wrapdb.mesonbuild.com/v2/freetype2_2.15.0-1/get_source/freetype-2.15.0.tar.xz
source_filename = freetype-2.15.0.tar.xz
source_hash = 93cd47eb719c325107f2d3cf087d06299e944c3b48a40b55537302304dea1dd5
[provide]
dependency_names = freetype2
",
    ),
    (
        "harfbuzz",
        "\
[wrap-file]
directory = harfbuzz-13.0.1
source_url = https://github.com/harfbuzz/harfbuzz/releases/download/13.0.1/harfbuzz-13.0.1.tar.xz
source_filename = harfbuzz-13.0.1.tar.xz
source_hash = 3553d943401c34ab9b8c75f35cdb8452ca660233b0e9d4a22395ce5245484bd7
source_fallback_url = https://wrapdb.mesonbuild.com/v2/harfbuzz_13.0.1-1/get_source/harfbuzz-13.0.1.tar.xz
[provide]
dependency_names = harfbuzz, harfbuzz-cairo, harfbuzz-gobject, harfbuzz-icu, harfbuzz-subset
",
    ),
    (
        "fribidi",
        "\
[wrap-file]
directory = fribidi-1.0.18
source_url = https://github.com/fribidi/fribidi/releases/download/v1.0.18/fribidi-1.0.18.tar.xz
source_filename = fribidi-1.0.18.tar.xz
source_hash = 1de5e8073d035388b71d0b2d452b1da1f8caeea8a7702997b401fe1b6250727f
source_fallback_url = https://wrapdb.mesonbuild.com/v2/fribidi_1.0.18-1/get_source/fribidi-1.0.18.tar.xz
[provide]
dependency_names = fribidi
",
    ),
    (
        "zlib",
        "\
[wrap-file]
directory = zlib-1.3.2
source_url = https://github.com/madler/zlib/releases/download/v1.3.2/zlib-1.3.2.tar.xz
source_fallback_url = https://wrapdb.mesonbuild.com/v2/zlib_1.3.2-1/get_source/zlib-1.3.2.tar.xz
source_filename = zlib-1.3.2.tar.xz
source_hash = d7a0654783a4da529d1bb793b7ad9c3318020af77667bcae35f95d0e42a792f3
patch_filename = zlib_1.3.2-1_patch.zip
patch_url = https://wrapdb.mesonbuild.com/v2/zlib_1.3.2-1/get_patch
patch_hash = 5ae7a2e92f823df118cfb8c1b23d94e3117864392b3446581d669049b2fba6dd
[provide]
dependency_names = zlib
",
    ),
    (
        "uchardet",
        "\
[wrap-file]
directory = uchardet-0.0.8
source_url = https://www.freedesktop.org/software/uchardet/releases/uchardet-0.0.8.tar.xz
source_filename = uchardet-0.0.8.tar.xz
source_hash = e97a60cfc00a1c147a674b097bb1422abd9fa78a2d9ce3f3fdcc2e78a34ac5f0
patch_filename = uchardet_0.0.8-1_patch.zip
patch_url = https://wrapdb.mesonbuild.com/v2/uchardet_0.0.8-1/get_patch
patch_hash = 08077037aabc920d461794e8d81596efe80b9a7d7792e090fd89db9c1dc9fd76
source_fallback_url = https://github.com/mesonbuild/wrapdb/releases/download/uchardet_0.0.8-1/uchardet-0.0.8.tar.xz
[provide]
uchardet = uchardet_dep
",
    ),
    (
        "libdrm",
        "\
[wrap-file]
directory = libdrm-2.4.134
source_url = https://dri.freedesktop.org/libdrm/libdrm-2.4.134.tar.xz
source_filename = libdrm-2.4.134.tar.xz
source_hash = ac5e74d157830eb8bee44c6a6bf3ad49774ef0dd2a72bdad74a8f20308b52a95
source_fallback_url = https://wrapdb.mesonbuild.com/v2/libdrm_2.4.134-1/get_source/libdrm-2.4.134.tar.xz
[provide]
dependency_names = libdrm, libdrm_amdgpu, libdrm_etnaviv, libdrm_exynos, libdrm_freedreno, libdrm_intel, libdrm_nouveau, libdrm_omap, libdrm_radeon, libdrm_tegra
",
    ),
    (
        "libdisplay-info",
        "\
[wrap-file]
directory = libdisplay-info-0.4.0
source_url = https://gitlab.freedesktop.org/emersion/libdisplay-info/-/releases/0.4.0/downloads/libdisplay-info-0.4.0.tar.xz
source_filename = libdisplay-info-0.4.0.tar.xz
source_hash = 43b180baa143e2035654759d84e2b2f5ee77d5fe817c423838c7fe59c0d68459
[provide]
dependency_names = libdisplay-info
",
    ),
    (
        "ffnvcodec",
        "\
[wrap-file]
directory = nv-codec-headers-13.0.19.1
source_url = https://github.com/FFmpeg/nv-codec-headers/releases/download/n13.0.19.1/nv-codec-headers-13.0.19.1.tar.gz
source_filename = nv-codec-headers-13.0.19.1.tar.gz
source_hash = eab9d02d461035a4baded23d4f2e2834e5b17934820b79cea45baaf0c85383eb
patch_directory = ffnvcodec
[provide]
dependency_names = ffnvcodec
",
    ),
    (
        "win-iconv",
        "\
[wrap-file]
directory = win-iconv-0.0.9
source_url = https://github.com/win-iconv/win-iconv/archive/refs/tags/v0.0.9.tar.gz
source_filename = win-iconv-0.0.9.tar.gz
source_hash = f97e11b44576830bcb7363146f65dfe748f55f800da0ac876350ffb3f765d5de
source_fallback_url = https://github.com/mesonbuild/wrapdb/releases/download/win-iconv_0.0.9-1/win-iconv-0.0.9.tar.gz
patch_filename = win-iconv_0.0.9-1_patch.zip
patch_url = https://wrapdb.mesonbuild.com/v2/win-iconv_0.0.9-1/get_patch
patch_hash = b732c2afe5c9bca0543093478ed6f21249f950f200667dc8dfae1ffb1f845694
[provide]
dependency_names = iconv
program_names = win_iconv
",
    ),
];

const OPTIONS: &[&str] = &[
    "-Dmpv:gpl=false",
    "-Dmpv:libmpv=true",
    "-Dmpv:cplayer=false",
    "-Dmpv:build-date=false",
    "-Dmpv:gl=enabled",
    "-Dmpv:plain-gl=enabled",
    "-Dmpv:iconv=enabled",
    "-Dmpv:uchardet=enabled",
    "-Dmpv:vector=enabled",
    "-Dmpv:zlib=enabled",
    "-Dffmpeg:gpl=disabled",
    "-Dffmpeg:version3=disabled",
    "-Dffmpeg:nonfree=disabled",
    "-Dffmpeg:programs=disabled",
    "-Dffmpeg:tests=disabled",
    "-Dffmpeg:avdevice=disabled",
    "-Dffmpeg:encoders=disabled",
    "-Dffmpeg:vulkan=disabled",
    "-Dffmpeg:libdav1d=enabled",
    "-Dffmpeg:zlib=enabled",
    "-Dffmpeg:bzlib=disabled",
    "-Dffmpeg:lzma=disabled",
    "-Dffmpeg:appkit=disabled",
    "-Dffmpeg:avfoundation=disabled",
    "-Dffmpeg:coreimage=disabled",
    "-Dffmpeg:metal=disabled",
    "-Dffmpeg:d3d12va=disabled",
    "-Dffmpeg:mediafoundation=disabled",
    "-Dlibplacebo:demos=false",
    "-Dlibplacebo:opengl=enabled",
    "-Dlibplacebo:vulkan=disabled",
    "-Dlibplacebo:d3d11=disabled",
    "-Ddav1d:enable_tools=false",
    "-Ddav1d:enable_tests=false",
    "-Dopenssl:c_std=gnu11",
    "-Dfreetype2:harfbuzz=disabled",
    "-Dfreetype2:png=disabled",
    "-Dfreetype2:brotli=disabled",
    "-Dfreetype2:bzip2=disabled",
    "-Dfreetype2:hvf=disabled",
    "-Dharfbuzz:freetype=enabled",
    "-Dharfbuzz:icu=disabled",
    "-Dharfbuzz:glib=disabled",
    "-Dharfbuzz:cairo=disabled",
    "-Dharfbuzz:tests=disabled",
    "-Dharfbuzz:utilities=disabled",
];

const LINUX_OPTIONS: &[&str] = &[
    "-Dmpv:alsa=enabled",
    "-Dmpv:cuda-hwaccel=enabled",
    "-Dmpv:cuda-interop=enabled",
    "-Dmpv:drm=enabled",
    "-Dmpv:egl=enabled",
    "-Dmpv:pulse=enabled",
    "-Dmpv:vaapi=enabled",
    "-Dmpv:vaapi-drm=enabled",
    "-Dffmpeg:cuvid=enabled",
    "-Dffmpeg:libdrm=enabled",
    "-Dffmpeg:nvdec=enabled",
    "-Dffmpeg:openssl=enabled",
    "-Dffmpeg:vaapi=enabled",
    "-Dlibass:fontconfig=enabled",
];

const WINDOWS_OPTIONS: &[&str] = &[
    "--vsenv",
    "-Db_vscrt=mt",
    "-Dmpv:cuda-hwaccel=enabled",
    "-Dmpv:cuda-interop=enabled",
    "-Dmpv:d3d-hwaccel=enabled",
    "-Dmpv:d3d9-hwaccel=enabled",
    "-Dmpv:d3d11=disabled",
    "-Dmpv:wasapi=enabled",
    "-Dmpv:win32-threads=enabled",
    "-Dmpv:win32-smtc=disabled",
    "-Dffmpeg:cuvid=enabled",
    "-Dffmpeg:d3d11va=enabled",
    "-Dffmpeg:dxva2=enabled",
    "-Dffmpeg:nvdec=enabled",
    "-Dffmpeg:openssl=disabled",
    "-Dffmpeg:schannel=enabled",
];

const MACOS_OPTIONS: &[&str] = &[
    "-Dmpv:avfoundation=disabled",
    "-Dmpv:cocoa=enabled",
    "-Dmpv:coreaudio=enabled",
    "-Dmpv:gl-cocoa=enabled",
    "-Dmpv:macos-cocoa-cb=disabled",
    "-Dmpv:swift-build=disabled",
    "-Dmpv:videotoolbox-gl=enabled",
    "-Dffmpeg:audiotoolbox=enabled",
    "-Dffmpeg:openssl=enabled",
    "-Dffmpeg:securetransport=disabled",
    "-Dffmpeg:videotoolbox=enabled",
];

const WINDOWS_TOOLCHAIN: &str = "\
[binaries]
c = 'clang'
cpp = 'clang++'
c_ld = 'lld-link'
cpp_ld = 'lld-link'
windres = 'llvm-rc'
";

/// ARCH stands for `x86_64` or `arm64`, CPU for `x86_64` or `aarch64`.
const MACOS_CROSS: &str = "\
[binaries]
c = ['clang', '-arch', 'ARCH']
cpp = ['clang++', '-arch', 'ARCH']
objc = ['clang', '-arch', 'ARCH']
ar = 'ar'
strip = 'strip'
pkg-config = 'pkg-config'
[host_machine]
system = 'darwin'
subsystem = 'macos'
cpu_family = 'CPU'
cpu = 'CPU'
endian = 'little'
";

/// Meson, and Ninja for Linux, macOS and Windows.
const TOOLS: &str = "\
meson==1.12.1 --hash=sha256:930bc7542cbd9f57009e182fd014eba48cf1a0180a7b9006d2d32d8f168d8b02
ninja==1.13.2 --hash=sha256:65a24341b5ac09fcadcc37082660be40a94174e51a937fabf6e2cae26225fa2c \\
--hash=sha256:d775a5e43e9088f507a6250d57fcf5678eb31268c545feb5064ffeee33735622 \\
--hash=sha256:fd82e26c0706ad4ab88e5fdd26f3fab0a987a90f810160f6c322e752c6af298b \\
--hash=sha256:1293f4078278b70d0ee4b6cc8f3a9e030656c9b2f59909970343c4fe76070118
";

const MESON_BUILD: &str = "\
project('cineo-libmpv', 'c')
frameworks = host_machine.system() == 'darwin' ? ['-framework', 'IOSurface'] : []
executable('check', 'check.c', dependencies: dependency('mpv'), link_args: frameworks)
";

const CHECK_C: &str = "\
#include <mpv/client.h>
int main(void) { mpv_terminate_destroy(mpv_create()); return 0; }
";

const FFNVCODEC_BUILD: &str = "\
project('ffnvcodec', version: '13.0.19.1')
meson.override_dependency('ffnvcodec', declare_dependency(include_directories: 'include'))
";

/// Changes to the sources: file, text and its replacement.
const EDITS: &[(&str, &str, &str)] = &[
    // The Meson port refuses OpenSSL 3 in LGPL-2.1 builds too; only GPL-2 ones
    // conflict with it.
    (
        "ffmpeg/meson.build",
        "not get_option('version3').disabled() or get_option('gpl').disabled() or not get_option('nonfree').disabled()",
        "not get_option('gpl').disabled() and get_option('version3').disabled() and get_option('nonfree').disabled()",
    ),
    // mpv only looks for this GUID when it builds its Direct3D 11 output.
    (
        "mpv-0.42.0/video/out/gpu/d3d11_helpers.h",
        "#if !HAVE_DXGI_DEBUG_D3D11",
        "#if 0",
    ),
    // Its Direct3D 11 video filter needs this file even without that output.
    (
        "mpv-0.42.0/meson.build",
        "or (features['vulkan'] and win32)\n    sources += files('video/out/gpu/d3d11_helpers.c')",
        "or win32\n    sources += files('video/out/gpu/d3d11_helpers.c')",
    ),
    // On macOS mpv calls code that only exists when it is built with Swift.
    (
        "mpv-0.42.0/meson.build",
        "'osdep/mac/app_bridge.m',\n                     'player/clipboard/clipboard-mac.m')",
        "'osdep/mac/app_bridge.m')",
    ),
    (
        "mpv-0.42.0/player/clipboard/clipboard.c",
        "#if HAVE_COCOA\n",
        "#if HAVE_COCOA && HAVE_SWIFT\n",
    ),
    (
        "mpv-0.42.0/player/main.c",
        "#if HAVE_COCOA\n",
        "#if HAVE_COCOA && HAVE_SWIFT\n",
    ),
    (
        "mpv-0.42.0/input/input.c",
        "#if HAVE_COCOA\n",
        "#if HAVE_COCOA && HAVE_SWIFT\n",
    ),
];

/// The license texts a release must carry: project, file and name.
const LICENSES: &[(&str, &str, &str)] = &[
    ("ffmpeg", "COPYING.LGPLv2.1", "ffmpeg-LGPL-2.1"),
    ("mpv", "LICENSE.LGPL", "mpv-LGPL-2.1"),
    ("mpv", "Copyright", "mpv-Copyright"),
    ("openssl", "LICENSE.txt", "openssl-Apache-2.0"),
    ("dav1d", "COPYING", "dav1d-BSD-2-Clause"),
    ("libass", "COPYING", "libass-ISC"),
    ("freetype", "LICENSE.TXT", "freetype"),
    ("freetype", "docs/FTL.TXT", "freetype-FTL"),
    ("fribidi", "COPYING", "fribidi-LGPL-2.1"),
    ("harfbuzz", "COPYING", "harfbuzz-MIT"),
    ("libplacebo", "LICENSE", "libplacebo-LGPL-2.1"),
    ("libplacebo", "3rdparty/glad/LICENSE", "libplacebo-glad"),
    (
        "libplacebo",
        "3rdparty/fast_float/LICENSE-MIT",
        "libplacebo-fast_float-MIT",
    ),
    ("zlib", "LICENSE", "zlib"),
    ("libdisplay-info", "LICENSE", "libdisplay-info-MIT"),
    ("uchardet", "COPYING", "uchardet-MPL-1.1"),
    ("libdrm", "xf86drm.h", "libdrm-MIT"),
    (
        "nv-codec-headers",
        "include/ffnvcodec/dynlink_loader.h",
        "nv-codec-headers-MIT",
    ),
];

fn main() -> Result {
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS")?;
    if os == "android" {
        return Ok(());
    }
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH")?;
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let root = manifest.ancestors().nth(2).ok_or("no workspace")?;
    let out = root.join("target/libmpv").join(std::env::var("TARGET")?);
    fs::create_dir_all(&out)?;
    let lock = File::create(out.join("lock"))?;
    lock.lock()?;
    let built_by = out.join("built-by.rs");
    if fs::read_to_string(&built_by).ok().as_deref() != Some(include_str!("build.rs")) {
        // A build that fails must not leave the stamp of the one it replaces.
        if built_by.exists() {
            fs::remove_file(&built_by)?;
        }
        build(&out, &os, &arch)?;
        fs::write(&built_by, include_str!("build.rs"))?;
    }

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static:-bundle=mpv");
    let libraries: Vec<&str> = match os.as_str() {
        "windows" => WINDOWS.to_vec(),
        "macos" => vec!["c++", "iconv"],
        _ => LINUX.iter().map(|(_, name)| *name).chain(["m"]).collect(),
    };
    for name in libraries {
        println!("cargo:rustc-link-lib={name}");
    }
    if os == "macos" {
        for name in MACOS {
            println!("cargo:rustc-link-lib=framework={name}");
        }
    }
    Ok(())
}

fn build(out: &Path, os: &str, arch: &str) -> Result {
    for dir in ["src", "build", "pkgconfig", "tools", "licenses"] {
        if out.join(dir).exists() {
            fs::remove_dir_all(out.join(dir))?;
        }
    }
    if arch == "x86_64" {
        run(Command::new("nasm").arg("-v"))?;
    }

    // Meson sees only these packages, so whatever else is installed cannot
    // change the build.
    let pkgconfig = out.join("pkgconfig");
    fs::create_dir(&pkgconfig)?;
    for (package, _) in LINUX.iter().filter(|_| os == "linux") {
        let ask = |what: &str| run(Command::new("pkg-config").arg(what).arg(package));
        let (version, libs, cflags) = (ask("--modversion")?, ask("--libs")?, ask("--cflags")?);
        fs::write(
            pkgconfig.join(format!("{package}.pc")),
            format!(
                "Name: {package}\nDescription: {package}\nVersion: {version}\nLibs: {libs}\nCflags: {cflags}\n"
            ),
        )?;
    }

    let tools = out.join("tools");
    let (python, bin) = if cfg!(windows) {
        ("python", tools.join("Scripts"))
    } else {
        ("python3", tools.join("bin"))
    };
    run(Command::new(python).args(["-m", "venv"]).arg(&tools))?;
    let requirements = tools.join("requirements.txt");
    fs::write(&requirements, TOOLS)?;
    run(Command::new(bin.join("pip"))
        .args(["install", "--only-binary=:all:", "--require-hashes", "-r"])
        .arg(requirements))?;
    let ninja = bin.join(format!("ninja{}", std::env::consts::EXE_SUFFIX));
    let meson = || {
        let mut command = Command::new(bin.join("meson"));
        command
            .env("NINJA", &ninja)
            .env("PKG_CONFIG_LIBDIR", &pkgconfig)
            .env_remove("PKG_CONFIG_PATH")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "core.autocrlf")
            .env("GIT_CONFIG_VALUE_0", "false");
        if os == "macos" && std::env::var_os("MACOSX_DEPLOYMENT_TARGET").is_none() {
            command.env("MACOSX_DEPLOYMENT_TARGET", "11.0");
        }
        command
    };

    let (src, build) = (out.join("src"), out.join("build"));
    let subprojects = src.join("subprojects");
    fs::create_dir_all(subprojects.join("packagefiles/ffnvcodec"))?;
    fs::write(src.join("meson.build"), MESON_BUILD)?;
    fs::write(src.join("check.c"), CHECK_C)?;
    fs::write(
        subprojects.join("packagefiles/ffnvcodec/meson.build"),
        FFNVCODEC_BUILD,
    )?;
    let mut names = Vec::new();
    for (name, wrap) in SOURCES {
        if *name != "win-iconv" || os == "windows" {
            fs::write(subprojects.join(format!("{name}.wrap")), wrap)?;
            names.push(*name);
        }
    }
    run(meson()
        .args(["subprojects", "download", "-j", "1", "--sourcedir"])
        .arg(&src))?;
    for (file, from, to) in EDITS {
        let path = subprojects.join(file);
        let text = fs::read_to_string(&path)?;
        if !text.contains(from) {
            return Err(format!("{file} no longer has {from:?}").into());
        }
        fs::write(&path, text.replace(from, to))?;
    }

    let mut setup = meson();
    setup
        .args(["setup", "--buildtype=release", "--default-library=static"])
        .args(["-Db_staticpic=true", "--wrap-mode=nodownload"])
        .arg(format!("--force-fallback-for={}", names.join(",")))
        .args(OPTIONS);
    // The same CPU level as the Rust code (`.cargo/config.toml`). Clang may be
    // older than the one Visual Studio's C++ library asks for.
    let cpu = if arch == "x86_64" {
        "'-march=x86-64-v2',"
    } else {
        ""
    };
    let stl = "'-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH'";
    setup
        .arg(format!("-Dc_args=[{cpu}]"))
        .arg(format!("-Dcpp_args=[{cpu}{stl}]"))
        .arg(format!(
            "-Dopenssl:c_args=[{cpu}'-DOPENSSL_NO_AUTOLOAD_CONFIG']"
        ));
    let toolchain = src.join("toolchain.ini");
    match os {
        "windows" => {
            fs::write(&toolchain, WINDOWS_TOOLCHAIN)?;
            setup.arg("--native-file").arg(&toolchain);
            setup.args(WINDOWS_OPTIONS);
        }
        "macos" => {
            if arch != std::env::consts::ARCH {
                let apple = if arch == "aarch64" { "arm64" } else { arch };
                let cross = MACOS_CROSS.replace("ARCH", apple).replace("CPU", arch);
                fs::write(&toolchain, cross)?;
                setup.arg("--cross-file").arg(&toolchain);
            }
            setup.args(MACOS_OPTIONS);
        }
        _ => {
            setup.args(LINUX_OPTIONS);
        }
    }
    run(setup.args([&build, &src]))?;
    run(meson().arg("compile").arg("-C").arg(&build).arg("check"))?;

    let mut archives = Vec::new();
    find_archives(&build, &mut archives)?;
    let library = out.join(if os == "windows" {
        "mpv.lib"
    } else {
        "libmpv.a"
    });
    if library.exists() {
        fs::remove_file(&library)?;
    }
    match os {
        "windows" => {
            run(Command::new("llvm-lib")
                .arg(format!("-out:{}", library.display()))
                .args(&archives))?;
        }
        "macos" => {
            run(Command::new("libtool")
                .args(["-static", "-o"])
                .arg(&library)
                .args(&archives))?;
        }
        _ => join_linux(out, &library, archives)?,
    }

    fs::create_dir(out.join("licenses"))?;
    let projects = entries(&subprojects)?;
    for (project, file, name) in LICENSES {
        let dir = projects
            .iter()
            .find(|path| {
                let dir = path.file_name().unwrap_or_default().to_string_lossy();
                let version = dir.strip_prefix(project);
                path.is_dir() && version.is_some_and(|v| v.is_empty() || v.starts_with('-'))
            })
            .ok_or_else(|| format!("Meson downloaded no {project}"))?;
        let text = fs::read(dir.join(file)).map_err(|err| format!("{project}/{file}: {err}"))?;
        fs::write(out.join(format!("licenses/{name}.txt")), text)?;
    }
    for dir in ["src", "build", "pkgconfig", "tools"] {
        fs::remove_dir_all(out.join(dir))?;
    }
    Ok(())
}

/// Joins the archives into one object in which only mpv's functions are
/// visible, so its FreeType, OpenSSL and zlib cannot clash with the system's.
fn join_linux(out: &Path, library: &Path, mut archives: Vec<PathBuf>) -> Result {
    for (compiler, name) in [("c++", "libstdc++.a"), ("cc", "libatomic.a")] {
        let path = run(Command::new(compiler).arg(format!("-print-file-name={name}")))?;
        archives.push(path.into());
    }
    let object = out.join("libmpv.o");
    run(Command::new("ld")
        .args(["-r", "-d", "--force-group-allocation"])
        .args(["-u", "mpv_create", "-u", "mpv_render_context_create", "-o"])
        .arg(&object)
        .arg("--start-group")
        .args(&archives)
        .arg("--end-group"))?;
    run(Command::new("objcopy")
        .args(["--strip-debug", "--wildcard", "--keep-global-symbol=mpv_*"])
        .arg(&object))?;
    run(Command::new("ar").arg("rcs").arg(library).arg(&object))?;
    fs::remove_file(&object)?;
    Ok(())
}

/// Runs a command and returns what it printed.
#[expect(clippy::print_stderr, reason = "Cargo shows it when the build fails")]
fn run(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.output().map_err(|err| {
        format!("building libmpv needs {name} ({err}); see \"Build\" in README.md")
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        eprintln!("{command:?}\n{stdout}\n{stderr}");
        return Err(
            format!("{name} failed while building libmpv; see \"Build\" in README.md").into(),
        );
    }
    Ok(stdout.trim().to_owned())
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    Ok(paths)
}

fn find_archives(dir: &Path, found: &mut Vec<PathBuf>) -> Result {
    for path in entries(dir)? {
        if path.is_dir() {
            find_archives(&path, found)?;
        } else if path
            .extension()
            .is_some_and(|ext| ext == "a" || ext == "lib")
        {
            found.push(path);
        }
    }
    Ok(())
}
