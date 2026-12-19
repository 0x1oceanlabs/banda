#!/usr/bin/env bash
# Builds the frame's iOS app, a release: the link, the packages, the
# project Expo writes, the pods, then Xcode. What it says is Xcode's
# errors and its last word; the whole log's place where it failed.
#
#   client/phone/scripts/ios-build.sh <sdk> [more of xcodebuild's arguments]
#
# `ios-sim.sh` and `ios-device.sh` call it, each with its own signing.
set -euo pipefail
sdk="${1:?iphonesimulator or iphoneos}"
shift
cd "$(dirname "${BASH_SOURCE[0]}")/.."
# Homebrew keeps rustup's cargo out of the path: the link's build and
# the page's both ask for it.
command -v cargo >/dev/null || PATH="$(brew --prefix rustup)/bin:$PATH"
export PATH
scripts/link-ios.sh
scripts/page.sh ios
pnpm install --frozen-lockfile
pnpm exec expo prebuild --platform ios --clean --no-install
(cd ios && pod install)
log="$(mktemp)"
nice -n 10 xcodebuild -workspace ios/Banda.xcworkspace -scheme Banda -configuration Release -sdk "$sdk" \
  -derivedDataPath ios/build "$@" build >"$log" 2>&1 || true
grep -E " error: |errSec|BUILD (SUCCEEDED|FAILED)" "$log" | cut -c1-300 | tail -20
grep -q "BUILD SUCCEEDED" "$log" || { echo "the whole log: $log" >&2; exit 1; }
