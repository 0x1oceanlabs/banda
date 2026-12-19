#!/usr/bin/env bash
# Puts the page's built files into the app, where the native view serves
# them from (modules/banda-page): Android's assets, and iOS's bundle.
#
#   client/phone/scripts/page.sh <android|ios> [folder]
#
# `folder` holds the page as built, with its `index.html` (or BANDA_PAGE
# names it). Given none, it is `client/web`'s one build, made here: the
# folder the engine serves too. `fixtures/page` is a fixture that only
# tries the bridge.
set -euo pipefail
case "${1:-}" in
  android) to=modules/banda-page/android/src/main/assets/page ;;
  ios) to=modules/banda-page/ios/page ;;
  *) echo "page.sh <android|ios> [folder]" >&2; exit 1 ;;
esac
from="${2:-${BANDA_PAGE:-}}"
# A folder given is read from where the script was called.
[ -z "$from" ] || from="$(cd "$from" && pwd)"
cd "$(dirname "${BASH_SOURCE[0]}")/.."
if [ -z "$from" ]; then
  # The page's build asks cargo for the tiling's model.
  command -v cargo >/dev/null || { echo "no cargo in the path: the page's build needs it" >&2; exit 1; }
  (cd ../.. && pnpm --filter @banda/web build)
  from=../web/dist
fi
[ -f "$from/index.html" ] || { echo "no index.html in $from" >&2; exit 1; }
rm -rf "$to"
mkdir -p "$to"
# Left out, what the app's page never asks for: the sources' maps, and
# the window's other release channels.
rsync -a --exclude='*.map' --exclude=/channels "$from/" "$to/"
echo "the page in the app is $from"
