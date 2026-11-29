#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/common.sh
step "format"
scripts/fmt.sh --check
step "clippy"
cargo clippy --workspace --all-targets --locked -- -D warnings
step "clippy (sync worker, wasm32)"
if rustup target list --installed | grep -qx wasm32-unknown-unknown; then
  cargo clippy -p cineo-sync-server --lib --bins --target wasm32-unknown-unknown --locked -- -D warnings
else
  [[ -z "${CI:-}" ]] || die "the wasm32-unknown-unknown target is required in CI"
  echo "wasm32-unknown-unknown not installed; skipped. Install: rustup target add wasm32-unknown-unknown"
fi
step "tests"
if need cargo-nextest "cargo install --locked cargo-nextest"; then
  cargo nextest run --workspace --locked
else
  cargo test --workspace --locked
fi
[[ "${1:-}" == "--quick" ]] && exit 0
export RUST_LOG=warn
step "taplo"
if need taplo "cargo install --locked taplo-cli"; then
  taplo lint
fi
step "shellcheck"
if need shellcheck "your package manager"; then
  git ls-files -z '*.sh' | xargs -0 shellcheck -x --severity=warning
fi
step "typos"
if need typos "cargo install --locked typos-cli"; then
  typos
fi
step "cargo-machete"
if need cargo-machete "cargo install --locked cargo-machete"; then
  cargo machete --with-metadata
fi
step "doc references"
scripts/check-docs.sh
step "release scripts"
scripts/test-release.sh
scripts/release.sh notes
scripts/release.sh key
step "cargo-deny"
if need cargo-deny "cargo install --locked cargo-deny"; then
  cargo deny --config .config/deny.toml check
fi
step "android"
android_missing=""
[[ -n "${ANDROID_HOME:-}" ]] || android_missing+=" ANDROID_HOME"
have cargo-ndk || android_missing+=" cargo-ndk"
have java || [[ -n "${JAVA_HOME:-}" ]] || android_missing+=" JDK"
rustup target list --installed | grep -qx aarch64-linux-android || android_missing+=" aarch64-linux-android"
if [[ -n "${CI:-}" ]]; then
  echo "check (android) runs these in CI; skipped."
elif [[ -n $android_missing ]]; then
  echo "missing$android_missing; skipped. See docs/DEVELOPMENT.md#android"
else
  (
    source scripts/libmpv-android.env
    export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/$NDK_VERSION}"
    cargo ndk -t arm64-v8a -P "$ANDROID_API" clippy -p cineo-android --locked -- -D warnings
    cd android
    ./gradlew -Pcineo.werror assembleDebug testDebugUnitTest lintDebug
  )
fi
printf '\nAll checks passed.\n'
