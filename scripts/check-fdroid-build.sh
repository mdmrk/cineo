#!/usr/bin/env bash
set -euo pipefail

usage="usage: scripts/check-fdroid-build.sh <commit or tag> <reference APK>, as root in the fdroidserver buildserver image"
ref=${1:?$usage}
reference=$(realpath "${2:?$usage}")
[[ -f $reference ]] || die "$reference is not a file"
repo=$(cd "$(dirname "$0")/.." && pwd)
source "$repo/scripts/common.sh"
app=io.github.mdmrk.cineo
work=/home/vagrant/fdroiddata
git=(git -c safe.directory="$repo" -C "$repo")
commit=$("${git[@]}" rev-parse "$ref^{commit}")
cargo=$("${git[@]}" show "$commit:Cargo.toml")
version=$(workspace_version <(echo "$cargo"))
code=$(sed -n '/^\[workspace.metadata.android\]/,/^\[/s/^version-code = \([0-9]*\)/\1/p' <<<"$cargo")

apt-get update -qq
apt-get install -y -qq sudo python3-venv git >/dev/null
python3 -m venv /opt/fdroidserver
/opt/fdroidserver/bin/pip install --quiet fdroidserver==2.4.5
python3 -m http.server --bind 127.0.0.1 --directory "$(dirname "$reference")" 8000 >/dev/null 2>&1 &
server=$!
trap 'kill "$server"' EXIT

rm -rf "$work"
mkdir -p "$work/metadata"
"${git[@]}" show "$commit:docs/fdroid/$app.yml" >"$work/metadata/$app.yml"
python3 - "$work/metadata/$app.yml" "$version" "$code" "$commit" "$(basename "$reference")" <<'PY'
import re, sys
target, version, code, commit, reference = sys.argv[1:]
recipe = open(target).read()
for key, value in [
    (r"  - versionName", version),
    (r"    versionCode", code),
    (r"    commit", commit),
    (r"CurrentVersion", version),
    (r"CurrentVersionCode", code),
    (r"Binaries", f"http://127.0.0.1:8000/{reference}"),
]:
    recipe, count = re.subn(rf"(?m)^{key}: .*$", f"{key}: {value}", recipe)
    if count != 1:
        sys.exit(f"the recipe must have exactly one {key.strip(' -')}")
open(target, "w").write(recipe)
PY
printf 'sdk_path: /opt/android-sdk\ngradle: /usr/local/bin/gradlew-fdroid\n' >"$work/config.yml"
chmod 600 "$work/config.yml"
git -C "$work" init --quiet
git -C "$work" add .
git -C "$work" -c user.name=cineo -c user.email=cineo@localhost commit --quiet -m "$app $version"
chown -R vagrant:vagrant "$work"

cd "$work"
runuser -u vagrant -- env HOME=/home/vagrant /opt/fdroidserver/bin/fdroid build --on-server --no-tarball "$app:$code" 2>&1 |
  tee /tmp/fdroid-build.log
grep -q "compared built binary to supplied reference binary successfully" /tmp/fdroid-build.log
