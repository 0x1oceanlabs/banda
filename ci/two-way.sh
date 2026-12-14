#!/usr/bin/env bash
# The last Stable against this Banda, both ways (ADR 0183, decision 8;
# P4-3c, #3387): a Banda understands the last Stable. No method of the
# old `banda`'s is gone from the new one, and two rounds run, each in a
# state of its own: the old `banda` serves and the new one calls it, then
# the new one serves and the old one calls it. Each round:
#
# - a session opens (`banda status`: hello, welcome);
# - a Project is made and its Tasks listed;
# - where the old engine lacks a method the new `banda` has, the new one
#   is refused it and says which Banda to update.
#
#   ci/two-way.sh <new> <old>   each folder holds a `banda`
#
# It runs in a home of its own, which it removes after. The new `banda`
# is a version above the old, as a release of its commit is: a build by
# hand says 0.1.0, so build it with BANDA_VERSION, as
# .github/workflows/two-way.yml does.
set -euo pipefail

[[ -x ${1:-}/banda && -x ${2:-}/banda ]] || {
  echo "usage: ci/two-way.sh <folder of the new banda> <folder of the old banda>" >&2
  exit 2
}
new=$(cd "$1" && pwd)/banda
old=$(cd "$2" && pwd)/banda
HOME=$(mktemp -d)
export HOME
started=$SECONDS
step() { printf '\n== %s (%ss)\n' "$*" $((SECONDS - started)); }
fail() {
  echo "ci/two-way.sh: $*" >&2
  echo "-- the engine's log:" >&2
  cat "${BANDA_STATE:-/nowhere}/logs/engine.log" >&2 || true
  exit 1
}
# The engine a round started, stopped however the script ends, and the
# home it ran in.
served=
trap '[[ -z $served ]] || kill "$served" 2>/dev/null || true; rm -rf "$HOME"' EXIT
# An answer's field, by name.
field() { grep -o "\"$1\":\"[^\"]*\"" | head -1 | cut -d'"' -f4; }
# A version's number: 0.3159.0 is 3159.
number() { "$1" --version | head -1 | grep -o '[0-9]*\.[0-9]*\.[0-9]*' | head -1 | cut -d. -f2; }

echo "new: $("$new" --version | head -1)"
echo "old: $("$old" --version | head -1)"
(($(number "$new") > $(number "$old"))) ||
  fail "the new banda is no version above the old: build it with BANDA_VERSION"
# The methods each has, a name a line, as it lists them without an engine.
"$new" methods --json | sed -n 's/.*"method":"\([^"]*\)".*/\1/p' | sort -u >"$HOME/new.methods"
"$old" methods --json | sed -n 's/.*"method":"\([^"]*\)".*/\1/p' | sort -u >"$HOME/old.methods"
[[ -s $HOME/new.methods && -s $HOME/old.methods ]] || fail "a banda lists no methods"
gone=$(comm -23 "$HOME/old.methods" "$HOME/new.methods")
[[ -z $gone ]] || fail "gone from the new banda, which the old one's windows call: $gone"

# One round: `engine` serves, `caller` calls it.
round() {
  local engine=${!1} caller=${!2}
  step "The $1 engine, called by the $2 banda"
  # Both find the one engine by these, whatever Banda each is.
  export BANDA_STATE=$HOME/$1/state BANDA_CONFIG=$HOME/$1/config BANDA_CACHE=$HOME/$1/cache
  mkdir -p "$BANDA_STATE" "$BANDA_CONFIG" "$BANDA_CACHE"
  "$engine" serve >"$HOME/$1.out" 2>&1 &
  served=$!
  for _ in $(seq 120); do
    [[ -f $BANDA_STATE/engine.json ]] && break
    kill -0 "$served" 2>/dev/null || fail "banda serve ended: $(cat "$HOME/$1.out")"
    sleep 0.5
  done
  [[ -f $BANDA_STATE/engine.json ]] || fail "banda serve said nowhere it listens in a minute"

  local status made project tasks
  status=$("$caller" status) || fail "the $2 banda opens no session with the $1 engine: $status"
  echo "a session: $(field version <<<"$status") serves"
  made=$("$caller" call projects.create "{\"name\":\"Work $1\"}" 2>&1) ||
    fail "projects.create was refused: $made"
  project=$(field id <<<"$made")
  [[ -n $project ]] || fail "projects.create named no Project: $made"
  tasks=$("$caller" call agents.tasks '{}' --project "$project" 2>&1) ||
    fail "agents.tasks was refused: $tasks"
  grep -q '"tasks"' <<<"$tasks" || fail "agents.tasks listed no Tasks: $tasks"
  echo "a Project made and its Tasks listed"

  if [[ $1 == old ]]; then
    local lacking said
    lacking=$(comm -23 "$HOME/new.methods" "$HOME/old.methods" | head -1)
    if [[ -z $lacking ]]; then
      echo "the old engine has every method the new banda has"
    elif said=$("$caller" call "$lacking" '{}' --project "$project" 2>&1); then
      fail "$lacking, which the old engine has not, was answered: $said"
    else
      grep -q "update Banda" <<<"$said" ||
        fail "$lacking, which the old engine has not, was refused without saying which Banda to update: $said"
      echo "$lacking is refused: $said"
    fi
  fi

  "$engine" stop --force
  wait "$served" || fail "banda serve ended with $?: $(cat "$HOME/$1.out")"
  served=
}

round old new
round new old
step "Done"
