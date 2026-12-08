#!/usr/bin/env bash
step() { printf '\n==> %s\n' "$*"; }
die() {
  echo "$*" >&2
  exit 1
}
workspace_version() {
  sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "${1:-Cargo.toml}"
}
fetch() {
  local out=$1 sha=$2 url=$3
  echo "$sha  $out" | sha256sum -c --status - 2>/dev/null && return 0
  curl -fsSL --retry 5 --retry-all-errors -o "$out" "$url" &&
    echo "$sha  $out" | sha256sum -c --status - && return 0
  rm -f "$out"
  die "the download of $url does not match its pinned SHA-256 $sha"
}
