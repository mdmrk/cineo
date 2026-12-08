#!/usr/bin/env bash
step() { printf '\n==> %s\n' "$*"; }
die() {
  echo "$*" >&2
  exit 1
}
workspace_version() {
  sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "${1:-Cargo.toml}"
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
fetch() {
  local out=$1 sha=$2 url=$3
  echo "$sha  $out" | sha256sum -c --status - 2>/dev/null && return 0
  curl -fsSL --retry 5 --retry-all-errors -o "$out" "$url" &&
    echo "$sha  $out" | sha256sum -c --status - && return 0
  rm -f "$out"
  die "the download of $url does not match its pinned SHA-256 $sha"
}
