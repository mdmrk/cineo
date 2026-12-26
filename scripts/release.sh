#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
usage="usage: release.sh version TAG | compress DIR | assets DIR | notes | key | body TAG [PREVIOUS_TAG] | sign DIR TAG | publish DIR | tool DIR"
minisign_url=https://github.com/jedisct1/minisign/releases/download/2.0.1/minisign-2.0.1-linux.tar.gz
minisign_sha256=a6e6f0eb5affcd13b730fcd04acc0537c9260ef03eee0b510af2c35255c4273d
check_version() {
  local tag=${1:?$usage} version
  version=$(workspace_version)
  [[ -n $version ]] || die "Cargo.toml has no [workspace.package] version"
  [[ ${tag#v} == "$version" ]] ||
    die "the tag $tag names ${tag#v}, but Cargo.toml says $version; bump the version or retag"
}
check_assets() {
  local dir=${1:?$usage} expected=(
    cineo-arm32-android.apk
    cineo-arm64-android.apk
    cineo-licenses.zip
    cineo-universal-macos.dmg
    cineo-x86_64-linux.gz
    cineo-x86_64-windows-setup.exe
    cineo-x86_64-windows.exe.gz
    cineo.png
    install.ps1
    install.sh
  )
  diff <(printf '%s\n' "${expected[@]}" | sort) <(find "$dir" -mindepth 1 -maxdepth 1 -printf '%f\n' | sort) ||
    die "$dir does not hold exactly the release files (< missing, > extra)"
}
compress() {
  local dir=${1:?$usage}
  gzip -9 -n -f "$dir/cineo-x86_64-linux" "$dir/cineo-x86_64-windows.exe"
}
check_notes() {
  local version notes
  version=$(workspace_version)
  notes=docs/releases/v$version.md
  [[ -f $notes ]] || die "$notes is missing; write the notes of v$version with the version bump"
  grep -q '[^[:space:]]' "$notes" || die "$notes is empty"
}
check_key() {
  local key embedded
  [[ -f scripts/minisign.pub ]] || die "scripts/minisign.pub is missing"
  key=$(sed -n 2p scripts/minisign.pub)
  embedded=$(sed -n 's/^minisign_key=//p' scripts/install.sh)
  [[ -n $key && $key == "$embedded" ]] ||
    die "scripts/install.sh checks signatures with '$embedded', but scripts/minisign.pub holds '$key'"
  embedded=$(sed -n 's/^pub const PUBLIC_KEY: &str = "\(.*\)";$/\1/p' crates/cineo-desktop/src/self_update.rs)
  [[ $key == "$embedded" ]] ||
    die "the Windows updater checks signatures with '$embedded', but scripts/minisign.pub holds '$key'"
}
body() {
  local tag=${1:?$usage} previous=${2:-} notes repo download
  notes=docs/releases/$tag.md
  [[ -f $notes ]] || die "$notes is missing; write the notes before tagging"
  repo=https://github.com/${GITHUB_REPOSITORY:-mdmrk/cineo}
  download=$repo/releases/download/$tag
  printf '**Download:** [Linux](%s) · [Windows](%s) · [macOS](%s) · [Android](%s) · [Android 32-bit](%s)\n\n' \
    "$download/cineo-x86_64-linux.gz" "$download/cineo-x86_64-windows-setup.exe" \
    "$download/cineo-universal-macos.dmg" \
    "$download/cineo-arm64-android.apk" "$download/cineo-arm32-android.apk"
  cat "$notes"
  [[ -z $previous ]] || printf '\n**Full changelog**: %s/compare/%s...%s\n' "$repo" "$previous" "$tag"
}
sign() {
  local dir=${1:?$usage} tag=${2:?$usage} sums
  sums=$dir/SHA256SUMS
  [[ -f $sums ]] || die "$sums is missing"
  [[ -n ${CINEO_MINISIGN_KEY:-} ]] || die "CINEO_MINISIGN_KEY is not set; refusing to publish unsigned checksums"
  [[ $(sed -n 1p <<<"$CINEO_MINISIGN_KEY") == "untrusted comment:"* && -n $(sed -n 2p <<<"$CINEO_MINISIGN_KEY") ]] ||
    die "CINEO_MINISIGN_KEY must hold the whole secret key file: its 'untrusted comment:' line and the key line below it"
  key=$(mktemp)
  trap 'rm -f "$key"' EXIT
  chmod 600 "$key"
  printf '%s\n' "$CINEO_MINISIGN_KEY" >"$key"
  minisign -S -s "$key" -m "$sums" -x "$sums.minisig" -t "cineo $tag SHA256SUMS" >/dev/null
  minisign -V -q -p scripts/minisign.pub -m "$sums" -x "$sums.minisig"
}
publish() {
  local dir=${1:?$usage} repo=$GITHUB_REPOSITORY tag=$GITHUB_REF_NAME previous notes flags=()
  if [[ $GITHUB_REF == refs/tags/* ]]; then
    [[ $tag != *-* ]] || flags=(--prerelease)
    previous=$(gh release view --repo "$repo" --json tagName --jq .tagName 2>/dev/null || true)
    notes=$(body "$tag" "$previous")
    gh release create "$tag" "$dir"/* --repo "$repo" --verify-tag "${flags[@]}" --title "$tag" --notes "$notes"
  elif gh release view prerelease --repo "$repo" >/dev/null 2>&1; then
    gh api -X PATCH "repos/$repo/git/refs/tags/prerelease" -f sha="$GITHUB_SHA" -F force=true >/dev/null
    gh release upload prerelease "$dir"/* --repo "$repo" --clobber
  else
    gh release create prerelease "$dir"/* --repo "$repo" --prerelease --target "$GITHUB_SHA" --title prerelease --notes ""
  fi
}
tool() {
  local dir=${1:?$usage}
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  fetch "$work/minisign.tar.gz" "$minisign_sha256" "$minisign_url"
  tar -xzf "$work/minisign.tar.gz" -C "$work" minisign-linux/x86_64/minisign 2>/dev/null
  mkdir -p "$dir"
  install -m 755 "$work/minisign-linux/x86_64/minisign" "$dir/minisign"
}
command=${1:-}
shift || true
case "$command" in
  version) check_version "$@" ;;
  compress) compress "$@" ;;
  assets) check_assets "$@" ;;
  notes) check_notes ;;
  key) check_key ;;
  body) body "$@" ;;
  sign) sign "$@" ;;
  publish) publish "$@" ;;
  tool) tool "$@" ;;
  *) die "$usage" ;;
esac
