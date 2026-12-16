#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
usage="usage: windows-setup.sh build DIR | test DIR"
dir=${2:?$usage}
setup=$dir/cineo-x86_64-windows-setup.exe
version=$(workspace_version)
compiler="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*'

build() {
  input=$(mktemp -d)
  trap 'rm -rf "$input"' EXIT
  cp "$dir/cineo-x86_64-windows.exe" "$input/cineo.exe"
  /c/Windows/System32/tar.exe -xf "$(cygpath -aw "$dir/cineo-licenses.zip")" -C "$(cygpath -aw "$input")"
  [[ -s $input/cineo-licenses/libmpv.md ]] || die "cineo-licenses.zip has no libmpv.md"
  "$compiler" /Q "/DVersion=$version" "/DRoot=$(cygpath -aw .)" "/DInput=$(cygpath -aw "$input")" \
    "/DOutput=$(cygpath -aw "$dir")" "$(cygpath -aw scripts/windows-setup.iss)"
  [[ -s $setup ]] || die "Inno Setup wrote no $setup"
}

run_silently() {
  "$1" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART || die "$1 failed with $?"
}

check_installed() {
  local reported shown
  cmp "$dir/cineo-x86_64-windows.exe" "$app/cineo.exe"
  reported=$("$app/cineo.exe" --version | tr -d '\r')
  [[ $reported == "cineo $version" ]] || die "the installed Cineo reports '$reported', not $version"
  [[ -s $app/licenses/libmpv.md && ! -e $app/licenses/stale.txt ]] || die "the license texts are not the release's"
  [[ -s $shortcut ]] || die "there is no Start menu shortcut"
  shown=$(reg query "$key" /v DisplayVersion | tr -d '\r' | awk '$1 == "DisplayVersion" { print $3 }')
  [[ $shown == "$version" ]] || die "Windows shows version '$shown', not $version"
}

check_removed() {
  for _ in $(seq 30); do
    [[ -e $app || -e $shortcut ]] || break
    sleep 1
  done
  [[ ! -e $app ]] || die "the uninstaller left $(find "$app")"
  [[ ! -e $shortcut ]] || die "the uninstaller left the shortcut"
  ! reg query "$key" >/dev/null 2>&1 || die "the uninstaller left its registry key"
}

try() {
  local id
  id=$(sed -n 's/^AppId={{\(.*\)}\r*$/\1/p' scripts/windows-setup.iss)
  [[ -n $id ]] || die "windows-setup.iss has no AppId"
  key="HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{$id}_is1"
  app=$(cygpath -u "$LOCALAPPDATA")/Programs/Cineo
  shortcut="$(cygpath -u "$APPDATA")/Microsoft/Windows/Start Menu/Programs/Cineo.lnk"
  [[ ! -e $app ]] || die "$app exists; the test would replace it"

  step "a new install, then one over it"
  run_silently "$setup"
  check_installed
  echo stale >"$app/licenses/stale.txt"
  echo changed >"$app/cineo.exe"
  run_silently "$setup"
  check_installed

  step "uninstall, with what an in-app update leaves"
  echo old >"$app/cineo.exe.old"
  echo new >"$app/licenses/new.txt"
  run_silently "$app/unins000.exe"
  check_removed
  step "the setup program installs and uninstalls Cineo $version"
}

case ${1:-} in
  build) build ;;
  test) try ;;
  *) die "$usage" ;;
esac
