#!/usr/bin/env bash
# Builds the frame for a real iPhone (a release for arm64), signed by the
# Mac's own Apple Development identity, and installs it on the phone.
#
#   client/phone/scripts/ios-device.sh <udid> <team>
#
# Needs the repository's own `pnpm install` done, since the contract and
# the core are read where they lie.
#
# Run it in a terminal of the Mac's own session: over ssh codesign cannot
# reach the login keychain (errSecInternalComponent). The first time macOS
# asks whether codesign may use the key: Always Allow.
set -euo pipefail
udid="${1:?the UDID of the phone (xcrun devicectl list devices)}"
team="${2:?the id of the Apple Developer team}"
cd "$(dirname "${BASH_SOURCE[0]}")/.."
scripts/ios-build.sh iphoneos -destination "id=$udid" -allowProvisioningUpdates \
  DEVELOPMENT_TEAM="$team" CODE_SIGN_STYLE=Automatic
xcrun devicectl device install app --device "$udid" ios/build/Build/Products/Release-iphoneos/Banda.app
