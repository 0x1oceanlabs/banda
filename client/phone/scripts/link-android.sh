#!/usr/bin/env bash
# Builds the link for Android: libbanda_link_ffi.so for each ABI, and the
# Kotlin bindings that match it, into the native module's `prebuilt/`.
#
#   client/phone/scripts/link-android.sh [abi ...]    (arm64-v8a alone by default)
#
# Needs cargo with the ABIs' targets for the repository's toolchain
# (`rustup target add aarch64-linux-android`), cargo-ndk, and
# ANDROID_NDK_HOME.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
out="$here/../modules/banda-link/android/prebuilt"
abis=("$@")
((${#abis[@]})) || abis=(arm64-v8a)

fail() { echo "link-android: $1" >&2; exit 1; }
cargo ndk --version >/dev/null 2>&1 || fail "no cargo-ndk (cargo install cargo-ndk)"
[[ -d ${ANDROID_NDK_HOME:-} ]] || fail "ANDROID_NDK_HOME is not a folder: '${ANDROID_NDK_HOME:-}'"

cd "$repo"
rm -rf "$out"
mkdir -p "$out"
targets=()
for abi in "${abis[@]}"; do targets+=(-t "$abi"); done

# `--crate-type cdylib`: the phone loads one library and nothing else of
# the crate. The builder's own paths are remapped, or the library carries
# them in its panic messages and two machines' builds differ.
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$repo=/banda" \
  cargo ndk "${targets[@]}" -P 24 -o "$out/jniLibs" \
  rustc --locked -p banda-link-ffi --lib --crate-type cdylib --release
# cargo-ndk copies every shared library it finds: iroh's own are not ours
# to ship.
find "$out/jniLibs" -name '*.so' ! -name 'libbanda_link_ffi.so' -delete

# The bindings, read from the host's build of the same sources: the phone's
# library is stripped and has no UniFFI metadata left.
cargo rustc --locked -p banda-link-ffi --lib --crate-type cdylib
host=""
for file in "${CARGO_TARGET_DIR:-$repo/target}"/debug/libbanda_link_ffi.{so,dylib}; do
  [[ -f $file ]] && host="$file"
done
[[ -n $host ]] || fail "the host's libbanda_link_ffi was not built"
cargo run --locked -q -p banda-link-ffi --features cli --bin uniffi-bindgen -- \
  generate --library "$host" --language kotlin --no-format --out-dir "$out/kotlin"
ls -l "$out"/jniLibs/*/libbanda_link_ffi.so
