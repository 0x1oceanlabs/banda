#!/usr/bin/env bash
# Builds the frame for the iOS simulator (Apple silicon), installs it on a
# simulator and starts it there, with no window of the Simulator's own.
#
#   client/phone/scripts/ios-sim.sh <simulator udid>   # xcrun simctl list devices
#
# Works over ssh: the simulator's app is signed ad hoc, with no key. It must
# be signed so: with no signature at all it has no entitlements, the
# Keychain refuses the device's seed, and the link does not start.
set -euo pipefail
udid="${1:?the UDID of a simulator (xcrun simctl list devices)}"
cd "$(dirname "${BASH_SOURCE[0]}")/.."
scripts/ios-build.sh iphonesimulator -arch arm64 CODE_SIGN_IDENTITY=-
xcrun simctl bootstatus "$udid" -b >/dev/null
xcrun simctl install "$udid" ios/build/Build/Products/Release-iphonesimulator/Banda.app
xcrun simctl launch "$udid" so.banda.phone
