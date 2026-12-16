#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
usage="usage: winget-manifest.sh VERSION DIR [SHA256SUMS]"
version=${1:?$usage}
version=${version#v}
out=${2:?$usage}/manifests/m/mdmrk/Cineo/$version
repo=https://github.com/mdmrk/cineo
file=cineo-x86_64-windows-setup.exe
url=$repo/releases/download/v$version/$file
schema=1.28.0

if [[ -n ${3:-} ]]; then
  sums=$(cat "$3")
else
  sums=$(curl -fsSL "$repo/releases/download/v$version/SHA256SUMS")
fi
sha=$(awk -v file="$file" '$2 == file { print toupper($1) }' <<<"$sums")
[[ $sha =~ ^[0-9A-F]{64}$ ]] || die "the SHA256SUMS of v$version has no line for $file"
id=$(sed -n 's/^AppId={{\(.*\)}$/\1/p' scripts/windows-setup.iss)
[[ -n $id ]] || die "windows-setup.iss has no AppId"

write() {
  {
    printf '# yaml-language-server: $schema=https://aka.ms/winget-manifest.%s.%s.schema.json\n\n' "$1" "$schema"
    printf 'PackageIdentifier: mdmrk.Cineo\nPackageVersion: %s\n' "$version"
    cat
    printf 'ManifestType: %s\nManifestVersion: %s\n' "$1" "$schema"
  } >"$out/mdmrk.Cineo$2.yaml"
}

mkdir -p "$out"
write version "" <<EOT
DefaultLocale: en-US
EOT
write installer .installer <<EOT
MinimumOSVersion: 10.0.0.0
InstallerType: inno
Scope: user
UpgradeBehavior: install
RequireExplicitUpgrade: true
ProductCode: '{$id}_is1'
Installers:
- Architecture: x64
  InstallerUrl: $url
  InstallerSha256: $sha
EOT
write defaultLocale .locale.en-US <<EOT
PackageLocale: en-US
Publisher: mdmrk
PublisherUrl: https://github.com/mdmrk
PublisherSupportUrl: $repo/issues
PrivacyUrl: https://mdmrk.github.io/cineo/privacy.html
PackageName: Cineo
PackageUrl: https://mdmrk.github.io/cineo/
License: MIT
LicenseUrl: $repo/blob/v$version/LICENSE
ShortDescription: A native media center for Stremio-protocol addons.
Description: |-
  Cineo is a native media center written in Rust. Install the addons you choose, browse and search their catalogs, and play their streams in a built-in player based on mpv. No account, no ads, no analytics.
  Cineo ships no content. It is not affiliated with Stremio.
Moniker: cineo
Tags:
- media-center
- mpv
- rust
- streaming
- video-player
ReleaseNotesUrl: $repo/releases/tag/v$version
EOT
echo "$out"
