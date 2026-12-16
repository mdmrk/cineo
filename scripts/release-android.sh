#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
source scripts/libmpv-android.env
source scripts/android.env

target=${1:-arm64-v8a}
case $target in
  arm64-v8a | armeabi-v7a) abis=("$target") ;;
  play) abis=(arm64-v8a armeabi-v7a) ;;
  *) die "unknown target $target: arm64-v8a, armeabi-v7a or play" ;;
esac

[[ $(cargo ndk --version) == *" $CARGO_NDK_VERSION"* ]] ||
  die "cargo-ndk $CARGO_NDK_VERSION is required, found: $(cargo ndk --version)"

for name in CINEO_KEYSTORE CINEO_KEYSTORE_PASSWORD CINEO_KEY_ALIAS CINEO_KEY_PASSWORD; do
  [[ -n ${!name:-} ]] || die "set $name: an unsigned app is never released"
done
[[ -s $CINEO_KEYSTORE ]] || die "$CINEO_KEYSTORE is missing or empty: an unsigned app is never released"
if [[ -z ${ANDROID_HOME:-} && -f android/local.properties ]]; then
  ANDROID_HOME=$(sed -n 's/^sdk\.dir=//p' android/local.properties)
fi
export ANDROID_HOME=${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}

libmpv=target/libmpv-android
pins=$(cat scripts/build-libmpv-android.sh scripts/libmpv-android.env | sha256sum | cut -d' ' -f1)
for abi in "${abis[@]}"; do
  suffix=
  [[ $abi == arm64-v8a ]] || suffix=-$abi
  if [[ $(cat "$libmpv/pins$suffix" 2>/dev/null) != "$pins" || ! -f $libmpv/out$suffix/libmpv.md ]]; then
    ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$NDK_VERSION" scripts/build-libmpv-android.sh "$abi"
    echo "$pins" >"$libmpv/pins$suffix"
  else
    echo "libmpv for $abi is up to date with its pins"
  fi
done

if [[ $target == play ]]; then
  (cd android && ./gradlew -Pcineo.play -Pcineo.abi="$(IFS=,; echo "${abis[*]}")" bundleRelease)
  scripts/package.sh play
else
  (cd android && ./gradlew "-Pcineo.abi=$target" assembleRelease)
  scripts/package.sh android "$target"
fi
