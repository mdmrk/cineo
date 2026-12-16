#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
rm -rf dist
mkdir -p dist
linux_glibc_max=2.39
version=$(workspace_version)
profile=${CINEO_CARGO_PROFILE:-release}

check_version() {
  local reported
  reported=$("$1" --version)
  [[ $reported == "cineo $version" ]] || die "$1 reports '$reported', but Cargo.toml says $version"
}

check_glibc() {
  local needed
  needed=$(objdump -T "$1" | grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' | sed 's/^GLIBC_//' | sort -Vu | tail -n 1)
  [[ -n $needed ]] || die "$1 links no glibc symbol"
  [[ $(printf '%s\n' "$needed" "$linux_glibc_max" | sort -V | tail -n 1) == "$linux_glibc_max" ]] ||
    die "$1 needs glibc $needed, above the $linux_glibc_max that Linux releases support"
}

check_linked() {
  local dynamic lib
  dynamic=$(readelf -dW "$1") || die "readelf cannot read $1"
  for lib in $(sed -n 's/.*(NEEDED).*\[\(.*\)\]$/\1/p' <<<"$dynamic"); do
    case $lib in
      libc.so.6 | libm.so.6 | libgcc_s.so.1 | ld-linux-x86-64.so.2) ;;
      libpulse.so.0 | libasound.so.2 | libEGL.so.1 | libva.so.2 | libva-drm.so.2 | libfontconfig.so.1) ;;
      *) die "$1 links $lib, which Linux releases must not need" ;;
    esac
  done
}

crate_dir() {
  local manifest
  manifest=$(cargo metadata --format-version 1 --locked |
    jq -r --arg name "$1" 'first(.packages[] | select(.name == $name) | .manifest_path)')
  [[ -n $manifest ]] || die "cargo metadata has no crate $1"
  dirname "$manifest"
}

licenses() {
  cp LICENSE "$1/cineo-MIT.txt"
  cp crates/cineo-desktop/assets/fonts/*-OFL.txt "$(crate_dir iconflow)/THIRD_PARTY_LICENSES_FONTS.md" "$1/"
  cp "target/libmpv/$2/licenses/"* "$1/"
  {
    cat <<EOT
# libmpv

Cineo for Linux, Windows and macOS contains libmpv and FFmpeg, linked
statically and built without GPL, version3 or nonfree code, so both are
LGPL-2.1-or-later (mpv-LGPL-2.1.txt, ffmpeg-LGPL-2.1.txt). Copyright the mpv
developers and the FFmpeg developers. The texts of the libraries they link
are next to this file; win-iconv (Windows) is in the public domain, and
GCC's libstdc++ (Linux) is under the GCC Runtime Library Exception.

To use your own build, put a libmpv.so.2, libmpv-2.dll or libmpv.2.dylib next
to the executable; it is used instead of the built-in one. Or change
crates/cineo-player/build.rs, which names every source and change, in
https://github.com/mdmrk/cineo at the tag of this release, and run
\`cargo build --release\`.

## Sources

EOT
    sed -nE 's/^(source_url|url|revision|source_hash) = /- /p' crates/cineo-player/build.rs
  } >"$1/libmpv.md"
}

check_load_align() {
  local aligns align
  aligns=$(readelf -lW "$2" | awk '$1 == "LOAD" { print $NF }')
  [[ -n $aligns ]] || die "$1: $(basename "$2") has no LOAD segment"
  for align in $aligns; do
    ((align >= $3)) || die "$1: $(basename "$2") has a LOAD segment aligned to $align, below $3"
  done
}

case "${1:-linux}" in
  linux)
    mkdir -p dist/cineo-licenses
    licenses dist/cineo-licenses x86_64-unknown-linux-gnu
    (cd dist && python3 -I -m zipfile -c cineo-licenses.zip cineo-licenses)
    rm -rf dist/cineo-licenses
    cp "target/$profile/cineo" dist/cineo-x86_64-linux
    check_version dist/cineo-x86_64-linux
    check_glibc dist/cineo-x86_64-linux
    check_linked dist/cineo-x86_64-linux
    cp crates/cineo-desktop/assets/brand/icon.png dist/cineo.png
    cp scripts/install.sh scripts/install.ps1 dist/
    ;;
  windows)
    cp "target/$profile/cineo.exe" dist/cineo-x86_64-windows.exe
    check_version dist/cineo-x86_64-windows.exe
    ;;
  android)
    abi=${2:-arm64-v8a}
    case $abi in
      arm64-v8a)
        apk=dist/cineo-arm64-android.apk
        libmpv=target/libmpv-android/out
        min_align=16384
        ;;
      armeabi-v7a)
        apk=dist/cineo-arm32-android.apk
        libmpv=target/libmpv-android/out-$abi
        min_align=4096
        ;;
      *) die "unknown ABI $abi: arm64-v8a or armeabi-v7a" ;;
    esac
    cp android/app/build/outputs/apk/release/app-release.apk "$apk"
    entries=$(unzip -Z1 "$apk")
    ! grep '^lib/' <<<"$entries" | grep -qv "^lib/$abi/" || die "$apk holds libraries for an ABI other than $abi"
    for required in assets/licenses/libmpv.md assets/licenses/mpv-LGPL-2.1.txt "lib/$abi/libcineo_android.so"; do
      grep -qxF "$required" <<<"$entries" || die "$apk has no $required"
    done
    named=$(sed -n 's/^- \(lib[^:]*\.so\): SHA-256 \([0-9a-f]\{64\}\)$/\1 \2/p' "$libmpv/libmpv.md")
    grep -q '^libmpv\.so ' <<<"$named" || die "$libmpv/libmpv.md names no libmpv.so"
    while read -r lib sha; do
      [[ $(unzip -p "$apk" "lib/$abi/$lib" | sha256sum | cut -d' ' -f1) == "$sha" ]] ||
        die "$apk: lib/$abi/$lib is missing or not the one libmpv.md names"
    done <<<"$named"
    libs=$(mktemp -d)
    unzip -q "$apk" "lib/$abi/*.so" -d "$libs"
    for so in "$libs/lib/$abi"/*.so; do
      text=$(strings -n 8 "$so")
      name=$(basename "$so")
      if [[ $profile == release ]]; then
        for leak in "$PWD" "$HOME" "${CARGO_HOME:-$HOME/.cargo}" "${RUSTUP_HOME:-$HOME/.rustup}"; do
          ! grep -qF -- "$leak" <<<"$text" || die "$apk: $name holds the build path $leak, so the build is not reproducible"
        done
        ! grep 'built on: ' <<<"$text" | grep -qv 'built on: Thu Jan  1 00:00:00 1970 UTC' ||
          die "$apk: $name holds a build date, so the build is not reproducible"
      fi
      check_load_align "$apk" "$so" "$min_align"
    done
    rm -rf "$libs"
    sdk=${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}
    build_tools=$(find "$sdk/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1)
    signer=$(sed -n 's/^AllowedAPKSigningKeys: //p' docs/fdroid/io.github.mdmrk.cineo.yml)
    digests=$("$build_tools/apksigner" verify --print-certs "$apk" | sed -n 's/.*certificate SHA-256 digest: //p' | sort -u)
    [[ $digests == "$signer" ]] || die "$apk is signed by ${digests:-nothing}, not the release key $signer that F-Droid allows"
    python3 -I - "$apk" <<'PY'
import struct, sys
data = open(sys.argv[1], "rb").read()
eocd = data.rfind(b"PK\x05\x06")
cd = struct.unpack("<I", data[eocd + 16:eocd + 20])[0]
assert data[cd - 16:cd] == b"APK Sig Block 42", "the APK has no signing block"
at = cd - struct.unpack("<Q", data[cd - 24:cd - 16])[0]
while at < cd - 24:
    length, block = struct.unpack("<QI", data[at:at + 12])
    if block == 0x504B4453:
        sys.exit(f"{sys.argv[1]}: the signing block carries Google's encrypted dependency info")
    at += 8 + length
PY
    ;;
  play)
    aab=dist/cineo-play.aab
    cp android/app/build/outputs/bundle/release/app-release.aab "$aab"
    entries=$(unzip -Z1 "$aab")
    abis=$(sed -n 's|^base/lib/\([^/]*\)/.*|\1|p' <<<"$entries" | sort -u | paste -sd' ')
    [[ $abis == "arm64-v8a armeabi-v7a" ]] || die "$aab holds libraries for '$abis', not for both ABIs"
    unpacked=$(mktemp -d)
    unzip -q "$aab" 'base/lib/*' 'base/assets/licenses/*' -d "$unpacked"
    [[ -s $unpacked/base/assets/licenses/mpv-LGPL-2.1.txt ]] || die "$aab has no mpv license"
    for abi in $abis; do
      [[ -s $unpacked/base/lib/$abi/libcineo_android.so ]] || die "$aab has no libcineo_android.so for $abi"
      named=$(sed -n 's/^- \(lib[^:]*\.so\): SHA-256 \([0-9a-f]\{64\}\)$/\1 \2/p' "$unpacked/base/assets/licenses/libmpv-$abi.md")
      grep -q '^libmpv\.so ' <<<"$named" || die "libmpv-$abi.md in $aab names no libmpv.so"
      while read -r lib sha; do
        echo "$sha  $unpacked/base/lib/$abi/$lib" | sha256sum -c --status - ||
          die "$aab: lib/$abi/$lib is missing or not the one libmpv-$abi.md names"
      done <<<"$named"
    done
    for so in "$unpacked"/base/lib/arm64-v8a/*.so; do
      check_load_align "$aab" "$so" 16384
    done
    rm -rf "$unpacked"
    release_key=$(sed -n 's/^AllowedAPKSigningKeys: //p' docs/fdroid/io.github.mdmrk.cineo.yml)
    signer=$(keytool -printcert -jarfile "$aab" | sed -n 's/^[[:space:]]*SHA256: //p' | head -n 1 | tr -d ':' | tr 'A-F' 'a-f')
    [[ $signer =~ ^[0-9a-f]{64}$ ]] || die "$aab is not signed"
    [[ $signer != "$release_key" ]] || die "$aab is signed with the release key; sign it with the upload key"
    ;;
  macos)
    work=$(mktemp -d)
    mkdir "$work/stage"
    app=$work/stage/Cineo.app
    contents=$app/Contents
    mkdir -p "$contents/MacOS" "$contents/Resources/licenses"
    lipo -create "target/aarch64-apple-darwin/$profile/cineo" \
      "target/x86_64-apple-darwin/$profile/cineo" -output "$contents/MacOS/cineo"
    check_version "$contents/MacOS/cineo"
    sed -e "s/__VERSION__/$version/g" -e "s/__BUILD__/${version%%-*}/g" \
      scripts/macos/Info.plist >"$contents/Info.plist"
    plutil -lint "$contents/Info.plist"
    iconset=$work/cineo.iconset
    mkdir -p "$iconset"
    icon=crates/cineo-desktop/assets/brand/icon.png
    for size in 16 32 128; do
      sips -z "$size" "$size" "$icon" --out "$iconset/icon_${size}x${size}.png" >/dev/null
      sips -z $((size * 2)) $((size * 2)) "$icon" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    cp "$icon" "$iconset/icon_256x256.png"
    iconutil -c icns "$iconset" -o "$contents/Resources/cineo.icns"
    licenses "$contents/Resources/licenses" aarch64-apple-darwin
    codesign --force --sign - "$app"
    codesign --verify --strict --deep "$app"
    lipo "$contents/MacOS/cineo" -verify_arch arm64 x86_64
    ln -s /Applications "$work/stage/Applications"
    hdiutil create -volname Cineo -srcfolder "$work/stage" -format UDZO dist/cineo-universal-macos.dmg
    rm -rf "$work"
    ;;
  *) die "unknown platform: $1" ;;
esac
ls -l dist
