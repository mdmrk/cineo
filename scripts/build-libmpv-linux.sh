#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/scripts/common.sh"
source "$root/scripts/libmpv-android.env"
source "$root/scripts/libmpv-linux.env"

for tool in cc c++ ld objcopy ar nm cmake git make nasm ninja perl pkg-config python3; do
  have "$tool" || die "$tool is required"
done

stage=/tmp/cineo-libmpv-linux
src=$stage/src
build=$stage/build
prefix=$stage/prefix
out=$root/target/libmpv-linux/out
rm -rf "$build" "$prefix" "$out"
mkdir -p "$src" "$build" "$prefix/lib/pkgconfig" "$out/lib" "$out/licenses"
export SOURCE_DATE_EPOCH=0
unset PKG_CONFIG_PATH PKG_CONFIG_SYSROOT_DIR PKG_CONFIG_LIBDIR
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
done <<<"$SOURCES$LINUX_SOURCES"

[[ -d $src/libplacebo/.git ]] || git clone --quiet "$LIBPLACEBO_GIT" "$src/libplacebo"
git -C "$src/libplacebo" fetch --quiet origin "$LIBPLACEBO_COMMIT"
git -C "$src/libplacebo" checkout --quiet --force "$LIBPLACEBO_COMMIT"
git -C "$src/libplacebo" submodule update --quiet --init --depth 1 \
  3rdparty/glad 3rdparty/jinja 3rdparty/markupsafe 3rdparty/fast_float
printf 'libplacebo %s %s\n' "$LIBPLACEBO_GIT" "$LIBPLACEBO_COMMIT" >>"$out/SOURCES"

step "shims for the system's libraries"
while read -r package name soname; do
  libdir=$(pkg-config --variable=libdir "$package") || die "the development files of $package are required"
  mkdir -p "$build/shim/$name"
  (
    cd "$build/shim/$name"
    python3 -I "$src/implib/implib-gen.py" -q --target x86_64-linux-gnu \
      --library-load-name "$soname" "$libdir/$soname" 2>/dev/null
    cc -O2 -fPIC -Wa,--noexecstack -c ./*.c ./*.S
    ar rcs "$prefix/lib/lib$name.a" ./*.o
  )
  cat >"$prefix/lib/pkgconfig/$package.pc" <<EOF
Name: $package
Description: loads $soname on first use
Version: $(pkg-config --modversion "$package")
Libs: -L$prefix/lib -l$name
Cflags: $(pkg-config --cflags "$package")
EOF
done <<EOF
libpulse pulse libpulse.so.0
alsa asound libasound.so.2
egl EGL libEGL.so.1
libva va libva.so.2
libva-drm va-drm libva-drm.so.2
fontconfig fontconfig libfontconfig.so.1
EOF
export PKG_CONFIG_LIBDIR=$prefix/lib/pkgconfig

meson_build() {
  local name=$1
  shift
  step "$name"
  "$meson" setup "$build/$name" "$src/$name" --prefix "$prefix" --libdir lib \
    --buildtype release --default-library static -Db_staticpic=true "$@"
  ninja -C "$build/$name" install >/dev/null
}

step "zlib"
(
  cd "$src/zlib"
  CFLAGS="-O3 -fPIC" ./configure --prefix="$prefix" --static >/dev/null
  make -j"$jobs" install >/dev/null
)
make -C "$src/nv-codec-headers" PREFIX="$prefix" install >/dev/null

step "uchardet"
cmake -S "$src/uchardet" -B "$build/uchardet" -G Ninja -DCMAKE_INSTALL_PREFIX="$prefix" \
  -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_BUILD_TYPE=Release -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
  -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DBUILD_SHARED_LIBS=OFF -DBUILD_BINARY=OFF >/dev/null
ninja -C "$build/uchardet" install >/dev/null

step "openssl"
mkdir -p "$build/openssl"
(
  cd "$build/openssl"
  "$src/openssl/Configure" linux-x86_64 --prefix="$prefix" --libdir=lib --openssldir=/etc/ssl \
    no-shared no-tests no-apps no-docs no-module no-autoload-config >/dev/null
  make -j"$jobs" build_libs >/dev/null
  make install_dev >/dev/null
)

meson_build libdrm -Dintel=disabled -Dradeon=disabled -Damdgpu=disabled -Dnouveau=disabled \
  -Dvmwgfx=disabled -Dtests=false -Dman-pages=disabled -Dvalgrind=disabled -Dcairo-tests=disabled
meson_build libdisplay-info
meson_build dav1d -Denable_tools=false -Denable_tests=false -Denable_examples=false -Denable_docs=false
meson_build freetype -Dbrotli=disabled -Dbzip2=disabled -Dharfbuzz=disabled -Dpng=disabled -Dzlib=disabled -Dtests=disabled
meson_build fribidi -Ddocs=false -Dbin=false -Dtests=false
meson_build harfbuzz -Dfreetype=enabled -Dglib=disabled -Dgobject=disabled -Dcairo=disabled \
  -Dchafa=disabled -Dicu=disabled -Dgraphite2=disabled -Dpng=disabled -Dzlib=disabled \
  -Dtests=disabled -Ddocs=disabled -Dutilities=disabled -Dintrospection=disabled -Dbenchmark=disabled
meson_build libass -Dfontconfig=enabled -Dlibunibreak=disabled \
  -Dtest=disabled -Dcompare=disabled -Dprofile=disabled -Dfuzz=disabled -Dcheckasm=disabled

step "ffmpeg"
mkdir -p "$build/ffmpeg"
(
  cd "$build/ffmpeg"
  "$src/ffmpeg/configure" --prefix="$prefix" --pkg-config-flags=--static \
    --extra-cflags="-I$prefix/include" --extra-ldflags="-L$prefix/lib" \
    --enable-static --disable-shared --enable-pic --disable-autodetect \
    --disable-programs --disable-doc --disable-avdevice \
    --disable-encoders --disable-muxers --enable-muxer=spdif --disable-devices \
    --enable-zlib --enable-openssl --enable-libdav1d \
    --enable-libdrm --enable-vaapi --enable-ffnvcodec --enable-nvdec --enable-cuvid >/dev/null
  make -j"$jobs" >/dev/null
  make install >/dev/null
)

meson_build libplacebo -Dvulkan=disabled -Dopengl=enabled -Dglslang=disabled -Dshaderc=disabled \
  -Dlcms=disabled -Dd3d11=disabled -Dlibdovi=disabled -Dunwind=disabled -Dxxhash=disabled \
  -Ddemos=false -Dtests=false -Dbench=false -Dfuzz=false
meson_build mpv -Dprefer_static=true -Dauto_features=disabled \
  -Dgpl=false -Dlibmpv=true -Dcplayer=false -Dtests=false -Dbuild-date=false \
  -Dgl=enabled -Dplain-gl=enabled -Degl=enabled -Ddrm=enabled -Dvaapi=enabled -Dvaapi-drm=enabled \
  -Dcuda-hwaccel=enabled -Dcuda-interop=enabled -Dpulse=enabled -Dalsa=enabled \
  -Diconv=enabled -Duchardet=enabled -Dvector=enabled -Dzlib=enabled

step "libmpv.a"
grep -ohE '\bfn mpv_[a-z_]+' "$root/crates/cineo-player/src/embedded/ffi/built_in.rs" |
  sed 's/^fn //' | sort -u >"$build/symbols"
[[ -s $build/symbols ]] || die "built_in.rs declares no mpv function"
archives=()
for lib in "$prefix"/lib/*.a; do
  archives+=("$lib")
done
mapfile -t roots < <(sed 's/^/--undefined=/' "$build/symbols")
ld -r -d --force-group-allocation -o "$build/libmpv.o" "${roots[@]}" --start-group "${archives[@]}" \
  "$(c++ -print-file-name=libstdc++.a)" "$(cc -print-file-name=libatomic.a)" --end-group
objcopy --strip-debug --keep-global-symbols="$build/symbols" "$build/libmpv.o"
ar rcs "$out/lib/libmpv.a" "$build/libmpv.o"

step "check"
global=$(nm -g --defined-only "$build/libmpv.o" | awk '$2 != "u" { print $3 }' | sort -u)
[[ $global == "$(cat "$build/symbols")" ]] || die "libmpv.a defines other global symbols than Cineo calls"
! grep -qE -- '--enable-(gpl|version3|nonfree)' "$build/ffmpeg/config.h" ||
  die "FFmpeg was configured with a GPL, version3 or nonfree flag"
! grep -q "^#define HAVE_GPL 1" "$build/mpv/config.h" || die "mpv was configured with GPL code"

license() { cp "$src/$1" "$out/licenses/linux-$2"; }
license ffmpeg/COPYING.LGPLv2.1 ffmpeg-LGPL-2.1.txt
license mpv/LICENSE.LGPL mpv-LGPL-2.1.txt
license mpv/Copyright mpv-Copyright.txt
license openssl/LICENSE.txt openssl-Apache-2.0.txt
license dav1d/COPYING dav1d-BSD-2-Clause.txt
license libass/COPYING libass-ISC.txt
license freetype/LICENSE.TXT freetype.txt
license freetype/docs/FTL.TXT freetype-FTL.txt
license fribidi/COPYING fribidi-LGPL-2.1.txt
license harfbuzz/COPYING harfbuzz-MIT.txt
license libplacebo/LICENSE libplacebo-LGPL-2.1.txt
license libplacebo/3rdparty/glad/LICENSE libplacebo-glad.txt
license libplacebo/3rdparty/fast_float/LICENSE-MIT libplacebo-fast_float-MIT.txt
license zlib/LICENSE zlib.txt
license libdisplay-info/LICENSE libdisplay-info-MIT.txt
license uchardet/COPYING uchardet-MPL-1.1.txt
license implib/LICENSE.txt implib-MIT.txt
sed '/^#/,$d' "$src/libdrm/xf86drm.h" >"$out/licenses/linux-libdrm-MIT.txt"
grep -q "Permission is hereby granted" "$out/licenses/linux-libdrm-MIT.txt" || die "libdrm's license text moved"
sed -n '1,/\*\//p' "$src/nv-codec-headers/include/ffnvcodec/dynlink_loader.h" >"$out/licenses/linux-nv-codec-headers-MIT.txt"

{
  cat <<EOF
# libmpv (Linux build only)

cineo-x86_64-linux contains libmpv and FFmpeg, linked statically and built
from unmodified sources without GPL, version3 or nonfree code, so both are
LGPL-2.1-or-later (linux-mpv-LGPL-2.1.txt, linux-ffmpeg-LGPL-2.1.txt).
Copyright the mpv developers and the FFmpeg developers. The other linux-*
files belong to the libraries they link. GCC's libstdc++ is also linked,
under the GCC Runtime Library Exception.

## Source

Built from these pinned upstream sources (name, URL, SHA-256; libplacebo is
a git commit) by scripts/build-libmpv-linux.sh, at the tag of this release
in https://github.com/mdmrk/cineo:

EOF
  sed 's/^/- /' "$out/SOURCES"
  cat <<EOF

## Using your own build

Put a libmpv.so.2 next to the cineo executable; it is used instead of the
built-in one. Or change the sources and link Cineo again:

    scripts/build-libmpv-linux.sh
    CINEO_LIBMPV_STATIC=\$PWD/target/libmpv-linux/out/lib \\
      cargo build -p cineo-desktop --release --locked --features static-libmpv
EOF
} >"$out/libmpv-linux.md"

step "done"
ls -l "$out/lib"
