#!/usr/bin/env bash
# Fetches the Chromium Banda's browser for Agents runs, as Banda does: the
# zip `apps/browser/engine/chromium.json` pins for Linux, checked by its
# hash, into the folder given, laid out as a machine's `data/browser` is.
# Prints the program, for `BANDA_CHROMIUM`: the window's tests that need
# the machine's browser run only where that names it (ADR 0132). ci.yml
# keeps the folder by the pin, so most runs fetch nothing.
set -euo pipefail

folder=${1:?chromium.sh: the folder to fetch it into}
pin=$(dirname "$0")/../apps/browser/engine/chromium.json
version=$(jq -r .version "$pin")
from=$(jq -r .from "$pin")
sha=$(jq -r '.files.linux64.sha256' "$pin")
name=chrome-headless-shell
program=$folder/$version/$name-linux64/$name

if [[ ! -x $program ]]; then
  work=$(mktemp -d)
  curl -fsSL --retry 3 -m 300 -o "$work/$name.zip" "$from/$version/linux64/$name-linux64.zip"
  echo "$sha  $work/$name.zip" | sha256sum -c - >&2
  mkdir -p "$folder/$version"
  unzip -q "$work/$name.zip" -d "$folder/$version"
  rm -r "$work"
fi
echo "$program"
