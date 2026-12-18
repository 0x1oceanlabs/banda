#!/usr/bin/env bash
# Starts the frame on a real iPhone that has it (`ios-device.sh` put it
# there), and says whether the phone is paired. Works over ssh: nothing
# here signs. The phone must be unlocked.
#
#   client/phone/scripts/ios-run.sh <udid>
set -euo pipefail
udid="${1:?the UDID of the phone (xcrun devicectl list devices)}"
app=so.banda.phone
xcrun devicectl device process launch --device "$udid" --terminate-existing "$app"
# The pairing is a text in the app's folder and no secret (the README).
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
if xcrun devicectl device copy from --device "$udid" --domain-type appDataContainer --domain-identifier "$app" \
  --source "Library/Application Support/paired.json" --destination "$out/paired.json" >/dev/null 2>&1; then
  echo "paired: $(cat "$out/paired.json")"
else
  echo "not paired yet"
fi
