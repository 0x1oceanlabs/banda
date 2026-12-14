#!/usr/bin/env bash
# Writes a cask into the tap, 0x1oceanlabs/homebrew-banda, so `brew
# upgrade` finds its release (ADR 0033, decision 6):
#
#   ci/tap.sh <banda|banda-dev> < cask.rb
#
# It pushes with the tap's deploy key, in TAP_KEY, commits nothing when
# the cask is there already, and refuses one below the cask there, as
# nothing goes back a version (ADR 0092, decision 10). release.yml writes
# a Dev's cask with it, due.yml the Stable's.
set -euo pipefail
name=$1
cask=$(cat)
versionOf() { sed -n 's/^ *version "\(.*\)"$/\1/p'; }
version=$(versionOf <<< "$cask")
# A cask that failed to be written is never pushed in its place.
[[ -n $version ]] || {
  echo "tap.sh: what was given is no cask with a version" >&2
  exit 1
}
key=$RUNNER_TEMP/tap-key
tap=$RUNNER_TEMP/tap
printf '%s\n' "$TAP_KEY" > "$key" && chmod 600 "$key"
export GIT_SSH_COMMAND="ssh -i $key -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new"
git clone -q --depth 1 git@github.com:0x1oceanlabs/homebrew-banda.git "$tap"
mkdir -p "$tap/Casks"
was=$(versionOf < "$tap/Casks/$name.rb" 2>/dev/null || true)
if [[ -n $was && $was != "$version" && $(printf '%s\n' "$was" "$version" | sort -V | tail -1) == "$was" ]]; then
  echo "tap.sh: $name is at $was in the tap, above $version: not written" >&2
  exit 1
fi
printf '%s\n' "$cask" > "$tap/Casks/$name.rb"
cd "$tap"
git add Casks
git diff --cached --quiet && exit 0
git commit -q -m "$name $version"
# Another push to the tap in between: this one goes on top.
git push -q || { git pull -q --rebase && git push -q; }
