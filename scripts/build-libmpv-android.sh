#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/scripts/common.sh"
source "$root/scripts/libmpv-android.env"

ndk=${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to NDK $NDK_VERSION}
grep -qx "Pkg.Revision = $NDK_VERSION" "$ndk/source.properties" || die "expected NDK $NDK_VERSION at $ndk"

abi=${1:-arm64-v8a}
stage=/tmp/cineo-libmpv-android
case $abi in
  arm64-v8a)
    out=$root/target/libmpv-android/out
    apk=cineo-arm64-android.apk
    script=scripts/build-libmpv-android.sh
    triple=aarch64-linux-android
    cpu_family=aarch64
    cpu=armv8-a
    openssl_target=android-arm64
    ;;
  armeabi-v7a)
    stage+=-$abi
    out=$root/target/libmpv-android/out-$abi
    apk=cineo-arm32-android.apk
    script="scripts/build-libmpv-android.sh $abi"
    triple=armv7a-linux-androideabi
    cpu_family=arm
    cpu=armv7-a
    openssl_target=android-arm
    ;;
  *) die "unknown ABI $abi: arm64-v8a or armeabi-v7a" ;;
esac
src=$stage/src
build=$stage/build
prefix=$stage/prefix
rm -rf "$build" "$prefix" "$out"
mkdir -p "$src" "$build" "$prefix" "$out/lib" "$out/licenses"

toolchain=$ndk/toolchains/llvm/prebuilt/linux-x86_64
cc=$toolchain/bin/$triple$ANDROID_API-clang
cxx=$toolchain/bin/$triple$ANDROID_API-clang++
export PATH="$toolchain/bin:$PATH"
export SOURCE_DATE_EPOCH=0
export PKG_CONFIG_LIBDIR=$prefix/lib/pkgconfig
unset PKG_CONFIG_PATH PKG_CONFIG_SYSROOT_DIR
jobs=$(nproc)

step "meson $MESON_VERSION"
if [[ ! -x $stage/venv/bin/meson ]] || [[ $("$stage/venv/bin/meson" --version) != "$MESON_VERSION" ]]; then
  python3 -m venv "$stage/venv"
  printf 'meson==%s --hash=sha256:%s\n' "$MESON_VERSION" "$MESON_SHA256" >"$stage/meson.txt"
  "$stage/venv/bin/pip" install --quiet --only-binary :all: --require-hashes -r "$stage/meson.txt"
fi
meson=$stage/venv/bin/meson

step "sources"
while read -r name url sha; do
  [[ -z $name ]] && continue
  archive=$src/$(basename "$url")
  fetch "$archive" "$sha" "$url"
  rm -rf "${src:?}/$name"
  mkdir -p "$src/$name"
  tar -xf "$archive" -C "$src/$name" --strip-components=1
  printf '%s %s %s\n' "$name" "$url" "$sha" >>"$out/SOURCES"
done <<<"$SOURCES"

if [[ ! -e $src/libplacebo ]]; then
  git clone --quiet "$LIBPLACEBO_GIT" "$src/libplacebo"
fi
if [[ -d $src/libplacebo/.git ]]; then
  git -C "$src/libplacebo" fetch --quiet origin "$LIBPLACEBO_COMMIT"
  git -C "$src/libplacebo" checkout --quiet --force "$LIBPLACEBO_COMMIT"
  git -C "$src/libplacebo" submodule update --quiet --init --depth 1 \
    3rdparty/glad 3rdparty/jinja 3rdparty/markupsafe 3rdparty/fast_float
fi
printf 'libplacebo %s %s\n' "$LIBPLACEBO_GIT" "$LIBPLACEBO_COMMIT" >>"$out/SOURCES"

cat >"$stage/cross.ini" <<EOF
[binaries]
c = '$cc'
cpp = '$cxx'
ar = '$toolchain/bin/llvm-ar'
strip = '$toolchain/bin/llvm-strip'
pkg-config = 'pkg-config'

[host_machine]
system = 'android'
cpu_family = '$cpu_family'
cpu = '$cpu'
endian = 'little'
EOF

meson_build() {
  local name=$1
  shift
  step "$name"
  "$meson" setup "$build/$name" "$src/$name" --cross-file "$stage/cross.ini" \
    --prefix "$prefix" --libdir lib --buildtype release --default-library static "$@"
  ninja -C "$build/$name" install >/dev/null
}

step "openssl"
mkdir -p "$build/openssl"
(
  cd "$build/openssl"
  ANDROID_NDK_ROOT=$ndk "$src/openssl/Configure" "$openssl_target" \
    "-D__ANDROID_API__=$ANDROID_API" -Wno-macro-redefined --prefix="$prefix" --libdir=lib \
    no-shared no-tests no-apps no-docs no-module >/dev/null
  make -j"$jobs" build_libs >/dev/null
  make install_dev >/dev/null
  sed -i 's|^Requires:.*|Libs: -L${libdir} -lssl -lcrypto\nLibs.private: -ldl -pthread\nCflags: -I${includedir}|' \
    "$prefix/lib/pkgconfig/openssl.pc"
  openssl_libs=$(pkg-config --static --libs openssl | xargs)
  [[ $openssl_libs == "-L$prefix/lib -lssl -lcrypto -ldl -pthread" ]] ||
    die "pkg-config gives OpenSSL's libraries as '$openssl_libs'"
)

meson_build dav1d -Denable_tools=false -Denable_tests=false -Denable_examples=false -Denable_docs=false
meson_build freetype -Dbrotli=disabled -Dbzip2=disabled -Dharfbuzz=disabled -Dpng=disabled -Dzlib=disabled -Dtests=disabled
meson_build fribidi -Ddocs=false -Dbin=false -Dtests=false
meson_build harfbuzz -Dfreetype=enabled -Dglib=disabled -Dgobject=disabled -Dcairo=disabled \
  -Dchafa=disabled -Dicu=disabled -Dgraphite2=disabled -Dpng=disabled -Dzlib=disabled \
  -Dtests=disabled -Ddocs=disabled -Dutilities=disabled -Dintrospection=disabled -Dbenchmark=disabled
meson_build libass -Dfontconfig=disabled -Drequire-system-font-provider=false -Dlibunibreak=disabled \
  -Dtest=disabled -Dcompare=disabled -Dprofile=disabled -Dfuzz=disabled -Dcheckasm=disabled

step "ffmpeg"
mkdir -p "$build/ffmpeg"
(
  cd "$build/ffmpeg"
  "$src/ffmpeg/configure" --prefix="$prefix" \
    --target-os=android --arch="$cpu_family" --cpu="$cpu" --enable-cross-compile \
    --cc="$(basename "$cc")" --cxx="$(basename "$cxx")" --nm=llvm-nm --ar=llvm-ar --ranlib=llvm-ranlib --strip=llvm-strip \
    --pkg-config=pkg-config --pkg-config-flags=--static \
    --enable-shared --disable-static --enable-pic \
    --disable-programs --disable-doc --disable-avdevice --disable-vulkan \
    --disable-encoders --disable-muxers --disable-devices \
    --enable-jni --enable-mediacodec --enable-openssl --enable-libdav1d >/dev/null
  make -j"$jobs" >/dev/null
  make install >/dev/null
)

meson_build libplacebo -Dvulkan=disabled -Dopengl=enabled -Dglslang=disabled -Dshaderc=disabled \
  -Dlcms=disabled -Dd3d11=disabled -Ddemos=false -Dtests=false -Dbench=false -Dfuzz=false

step "mpv"
"$meson" setup "$build/mpv" "$src/mpv" --cross-file "$stage/cross.ini" \
  --prefix "$prefix" --libdir lib --buildtype release --default-library shared -Dprefer_static=true \
  -Dc_link_args="['-Wl,--no-undefined', '-lc++_static', '-lc++abi']" \
  -Dgpl=false -Dlibmpv=true -Dcplayer=false -Dtests=false -Dbuild-date=false \
  -Dlua=disabled -Djavascript=disabled -Diconv=disabled -Dlibarchive=disabled \
  -Dlibbluray=disabled -Ddvdnav=disabled -Ddvda=disabled -Dcdda=disabled -Duchardet=disabled \
  -Dlibcurl=disabled -Dsubrandr=disabled \
  -Drubberband=disabled -Dlcms2=disabled -Dzimg=disabled -Dvapoursynth=disabled \
  -Djpeg=disabled -Dlibavdevice=disabled -Dcplugins=disabled \
  -Dvulkan=disabled -Dshaderc=disabled -Dspirv-cross=disabled \
  -Degl-android=enabled -Dandroid-media-ndk=enabled \
  -Daudiotrack=enabled -Daaudio=enabled -Dopensles=enabled \
  -Dmanpage-build=disabled -Dhtml-build=disabled -Dpdf-build=disabled
ninja -C "$build/mpv" install >/dev/null

step "check"
libs=(libmpv.so libavcodec.so libavfilter.so libavformat.so libavutil.so libswresample.so libswscale.so)
for lib in "${libs[@]}"; do
  cp -L "$prefix/lib/$lib" "$out/lib/$lib"
done

! strings "$out/lib/libavcodec.so" | grep -qE -- '--enable-(gpl|version3|nonfree)' ||
  die "FFmpeg was configured with a GPL, version3 or nonfree flag"
! grep -q "^#define HAVE_GPL 1" "$build/mpv/config.h" || die "mpv was configured with GPL code"
shipped=" ${libs[*]} "
system=" libc.so libm.so libdl.so liblog.so libandroid.so libEGL.so libGLESv2.so libGLESv3.so libOpenSLES.so libaaudio.so libmediandk.so libz.so "
for lib in "$out"/lib/*.so; do
  while read -r needed; do
    [[ $shipped == *" $needed "* || $system == *" $needed "* ]] ||
      die "$(basename "$lib") needs $needed, which is neither shipped nor part of Android"
  done < <(llvm-readelf -d "$lib" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
done

cp "$src/ffmpeg/COPYING.LGPLv2.1" "$out/licenses/ffmpeg-LGPL-2.1.txt"
cp "$src/mpv/LICENSE.LGPL" "$out/licenses/mpv-LGPL-2.1.txt"
cp "$src/openssl/LICENSE.txt" "$out/licenses/openssl-Apache-2.0.txt"
cp "$src/dav1d/COPYING" "$out/licenses/dav1d-BSD-2-Clause.txt"
cp "$src/libass/COPYING" "$out/licenses/libass-ISC.txt"
cp "$src/freetype/LICENSE.TXT" "$out/licenses/freetype.txt"
cp "$src/freetype/docs/FTL.TXT" "$out/licenses/freetype-FTL.txt"
cp "$src/fribidi/COPYING" "$out/licenses/fribidi-LGPL-2.1.txt"
cp "$src/harfbuzz/COPYING" "$out/licenses/harfbuzz-MIT.txt"
cp "$src/libplacebo/LICENSE" "$out/licenses/libplacebo-LGPL-2.1.txt"
cp "$src/libplacebo/3rdparty/glad/LICENSE" "$out/licenses/libplacebo-glad.txt"
cp "$src/libplacebo/3rdparty/fast_float/LICENSE-MIT" "$out/licenses/libplacebo-fast_float-MIT.txt"

{
  cat <<EOF
# libmpv (Android)

Cineo for Android contains libmpv and FFmpeg, built from unmodified
sources without GPL, version3 or nonfree code, so both are
LGPL-2.1-or-later (mpv-LGPL-2.1.txt and ffmpeg-LGPL-2.1.txt). Copyright
the mpv developers and the FFmpeg developers. The other license files
belong to the libraries they link.

## Files

The APK carries these, unmodified, in lib/$abi/:

EOF
  for lib in "${libs[@]}"; do
    printf -- '- %s: SHA-256 %s\n' "$lib" "$(sha256sum "$out/lib/$lib" | cut -d' ' -f1)"
  done
  cat <<EOF

## Source

The release does not carry their source. They were built, unmodified,
from these pinned upstream sources (name, URL, SHA-256; libplacebo is a
git commit):

EOF
  sed 's/^/- /' "$out/SOURCES"
  cat <<EOF

The script that built them is scripts/build-libmpv-android.sh with
scripts/libmpv-android.env, at the tag of this release in
https://github.com/mdmrk/cineo. With NDK $NDK_VERSION, python3 with venv,
perl, make, ninja, pkg-config, git, curl and strings, it downloads those
sources, checks their hashes and writes the libraries to ${out#"$root/"}/lib/:

    ANDROID_NDK_HOME=/path/to/ndk/$NDK_VERSION $script

## Using your own build

Cineo loads libmpv.so at runtime. A replacement must be built for
$abi, Android API level $ANDROID_API, with the same mpv client API.
With zip and the Android SDK build tools:

    mkdir -p lib/$abi
    cp /path/to/your/libmpv.so lib/$abi/
    cp $apk cineo-own.apk
    zip -0 cineo-own.apk lib/$abi/libmpv.so
    zipalign -f -P 16 4 cineo-own.apk cineo-own-aligned.apk
    apksigner sign --ks your-key.jks cineo-own-aligned.apk
    adb uninstall io.github.mdmrk.cineo
    adb install cineo-own-aligned.apk

Add the FFmpeg libraries the same way to replace them too. Android only
installs an APK over one signed with the same key, so Cineo must be
uninstalled first, which removes its library and settings.
EOF
} >"$out/libmpv.md"

step "done"
ls -l "$out/lib"
