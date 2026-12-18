#!/usr/bin/env bash
# Builds the link for the iPhone and its simulator (Apple silicon): the
# static library as an xcframework, and the Swift bindings that match it,
# into the native module's `prebuilt/`. On a Mac, with the two targets
# (`rustup target add aarch64-apple-ios aarch64-apple-ios-sim`).
#
#   client/phone/scripts/link-ios.sh
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
out="$here/../modules/banda-link/ios/prebuilt"
target="${CARGO_TARGET_DIR:-$repo/target}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Homebrew keeps rustup's cargo out of the path.
command -v cargo >/dev/null || PATH="$(brew --prefix rustup)/bin:$PATH"
cd "$repo"
for triple in aarch64-apple-ios aarch64-apple-ios-sim; do
  nice -n 10 cargo rustc --locked -p banda-link-ffi --lib --crate-type staticlib --release --target "$triple"
done
nice -n 10 cargo rustc --locked -p banda-link-ffi --lib --crate-type cdylib
cargo run --locked -q -p banda-link-ffi --features cli --bin uniffi-bindgen -- \
  generate --library "$target/debug/libbanda_link_ffi.dylib" --language swift --out-dir "$work/swift"

rm -rf "$out"
mkdir -p "$out" "$work/headers"
cp "$work"/swift/*FFI.h "$work/headers/"
cp "$work"/swift/*FFI.modulemap "$work/headers/module.modulemap"
xcodebuild -create-xcframework \
  -library "$target/aarch64-apple-ios-sim/release/libbanda_link_ffi.a" -headers "$work/headers" \
  -library "$target/aarch64-apple-ios/release/libbanda_link_ffi.a" -headers "$work/headers" \
  -output "$out/BandaLinkFFI.xcframework"
cp "$work"/swift/*.swift "$out/"
ls "$out"
