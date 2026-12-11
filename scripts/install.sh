#!/bin/sh
set -eu

repo=mdmrk/cineo
minisign_key=RWQPKOI7lXW1zBfoRntGmEe8QJf5TdJTDUZ4NEDFJtrSNdNmxrdBpHln
version=${CINEO_VERSION:-latest}
bin_dir=${XDG_BIN_HOME:-$HOME/.local/bin}
data_home=${XDG_DATA_HOME:-$HOME/.local/share}
state_home=${XDG_STATE_HOME:-$HOME/.local/state}
exe=$bin_dir/cineo
desktop=$data_home/applications/cineo.desktop
icon=$data_home/icons/hicolor/256x256/apps/cineo.png
licenses=$data_home/doc/cineo

say() { printf '%s\n' "$*"; }
die() {
  say "error: $*" >&2
  exit 1
}

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$exe" "$desktop" "$icon"
  rm -rf "$licenses"
  say "Cineo removed. Your addons and library stay in $state_home/cineo."
  exit 0
fi

[ "$(uname -s)" = Linux ] || die "this script is for Linux; on Windows use install.ps1, on macOS cineo-universal-macos.dmg"
[ "$(uname -m)" = x86_64 ] || die "no build for $(uname -m)"
command -v curl >/dev/null || die "curl is required"
command -v sha256sum >/dev/null || die "sha256sum is required"
command -v gzip >/dev/null || die "gzip is required"

if [ "$version" = latest ]; then
  base=https://github.com/$repo/releases/latest/download
else
  base=https://github.com/$repo/releases/download/$version
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

say "Downloading Cineo ($version)..."
executable=cineo-x86_64-linux.gz
if ! curl -fsL --retry 3 -o "$tmp/$executable" "$base/$executable"; then
  [ "$version" != latest ] || die "could not download $base/$executable"
  executable=cineo-x86_64-linux
fi
for file in $executable cineo.png cineo-licenses.zip SHA256SUMS; do
  [ -f "$tmp/$file" ] || curl -fsSL --retry 3 -o "$tmp/$file" "$base/$file" || die "could not download $base/$file"
done
(cd "$tmp" && grep -E " \*?($executable|cineo\.png|cineo-licenses\.zip)\$" SHA256SUMS >checked &&
  [ "$(wc -l <checked)" -eq 3 ] && sha256sum -c --quiet checked) ||
  die "checksum mismatch; nothing was installed"
if [ "$executable" != cineo-x86_64-linux ]; then
  gzip -dc "$tmp/$executable" >"$tmp/cineo-x86_64-linux" || die "the download does not unpack; nothing was installed"
fi
if command -v minisign >/dev/null; then
  if curl -fsSL --retry 3 -o "$tmp/SHA256SUMS.minisig" "$base/SHA256SUMS.minisig"; then
    minisign -V -q -P "$minisign_key" -m "$tmp/SHA256SUMS" -x "$tmp/SHA256SUMS.minisig" ||
      die "the release signature does not verify; nothing was installed"
  elif [ "$version" = latest ]; then
    die "the release has no signature; nothing was installed"
  else
    say "Note: $version has no signature; only its checksums were checked."
  fi
fi

mkdir -p "$bin_dir" "$(dirname "$desktop")" "$(dirname "$icon")"
install -m 755 "$tmp/cineo-x86_64-linux" "$exe.new"
mv -f "$exe.new" "$exe"
install -m 644 "$tmp/cineo.png" "$icon"
if command -v unzip >/dev/null; then
  rm -rf "$licenses"
  mkdir -p "$licenses"
  unzip -qj "$tmp/cineo-licenses.zip" -d "$licenses"
fi
cat >"$desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Cineo
Comment=Media center for Stremio-protocol addons
Exec="$exe"
Icon=cineo
Terminal=false
Categories=AudioVideo;Video;Player;
EOF
command -v update-desktop-database >/dev/null && update-desktop-database -q "$(dirname "$desktop")" || true

say "Installed $exe"
case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) say "Note: $bin_dir is not in your PATH; start Cineo from your app menu or add it." ;;
esac
