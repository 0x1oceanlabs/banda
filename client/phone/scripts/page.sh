#!/usr/bin/env bash
# Puts the page's built files into the app, where the native view serves
# them from (modules/banda-page): Android's assets, and iOS's bundle.
#
#   client/phone/scripts/page.sh [folder]
#
# `folder` holds the page as built for the phone, with its `index.html`.
# Given none (and no BANDA_PAGE), it is `fixtures/page`: a fixture that
# only tries the bridge, until the page's own entry for the phone is
# built (#4346).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
from="${1:-${BANDA_PAGE:-fixtures/page}}"
[ -f "$from/index.html" ] || { echo "no index.html in $from" >&2; exit 1; }
for to in modules/banda-page/android/src/main/assets/page modules/banda-page/ios/page; do
  rm -rf "$to"
  mkdir -p "$to"
  cp -R "$from/." "$to/"
done
echo "the page in the app is $from"
