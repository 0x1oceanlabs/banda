#!/usr/bin/env bash
# The last Stable against this Banda, both ways (ADR 0183, decision 8;
# P4-3c, #3387): a Banda understands the last Stable. Two rounds, each in
# a state of its own: the old `banda` serves and the new one calls it,
# then the new one serves and the old one calls it. Each round:
#
# - a session opens (`banda status`: hello, welcome);
# - a Project is made and its Tasks listed;
# - a method the caller has and the engine has not is refused, and the
#   caller says which Banda to update; where the engine has all the
#   caller's, it says so.
#
#   ci/two-way.sh <new> <old>   each folder holds a `banda`
#
# The container is ci/Dockerfile's Ubuntu, as ci/server.sh runs it, with
# docker or podman; BANDA_SERVER_IMAGE names another. Where neither is,
# `ci/two-way.sh --inside <new> <old>` runs the rounds as they are, in a
# home of their own it removes after.
#
# The new `banda` is a version above the old, as a release of its commit
# is: a build by hand says 0.1.0, so build it with BANDA_VERSION, as
# .github/workflows/two-way.yml does.
set -euo pipefail

if [[ ${1:-} != --inside ]]; then
  [[ -x ${1:-}/banda && -x ${2:-}/banda ]] || {
    echo "usage: ci/two-way.sh <folder of the new banda> <folder of the old banda>" >&2
    exit 2
  }
  new=$(cd "$1" && pwd)
  old=$(cd "$2" && pwd)
  here=$(cd "$(dirname "$0")" && pwd)
  image=${BANDA_SERVER_IMAGE:-$(sed -n 's/^FROM //p' "$here/Dockerfile" | head -1)}
  if docker info >/dev/null 2>&1; then
    runtime=docker
  elif command -v podman >/dev/null; then
    runtime=podman
  else
    echo "ci/two-way.sh: no docker answers here, and no podman" >&2
    exit 2
  fi
  "$runtime" run --rm --user 1000:1000 --env HOME=/tmp/home \
    --volume "$new/banda:/opt/new/banda:ro" \
    --volume "$old/banda:/opt/old/banda:ro" \
    --volume "$here/two-way.sh:/opt/two-way.sh:ro" \
    "$image" bash /opt/two-way.sh --inside /opt/new /opt/old
  exit 0
fi
new=$2 old=$3

# Inside the container from here, or a home of its own by hand.
HOME=$(mktemp -d)
export HOME
started=$SECONDS
step() { printf '\n== %s (%ss)\n' "$*" $((SECONDS - started)); }
fail() {
  echo "ci/two-way.sh: $*" >&2
  echo "-- the engine's log:" >&2
  cat "$BANDA_STATE/logs/engine.log" >&2 || true
  exit 1
}
# The engine a round started, stopped however the script ends, and the
# home it ran in.
served=
trap '[[ -z $served ]] || kill "$served" 2>/dev/null || true; rm -rf "$HOME"' EXIT
# An answer's field, by name, with no jq: the image has none.
field() { grep -o "\"$1\":\"[^\"]*\"" | head -1 | cut -d'"' -f4; }
# The methods a `banda` has, a name a line, as it lists them without an
# engine, whatever order its keys come in.
methods() {
  "$1" methods --json | sed -n 's/.*"method":"\([^"]*\)".*/\1/p' | sort -u
}
# A version's number: 0.3159.0 is 3159.
number() { "$1" --version | head -1 | grep -o '[0-9]*\.[0-9]*\.[0-9]*' | head -1 | cut -d. -f2; }

echo "new: $("$new/banda" --version | head -1)"
echo "old: $("$old/banda" --version | head -1)"
(($(number "$new/banda") > $(number "$old/banda"))) ||
  fail "the new banda is no version above the old: build it with BANDA_VERSION"
for side in "$new" "$old"; do
  [[ -n $(methods "$side/banda") ]] || fail "$side/banda lists no methods"
done

# One round: `engine` serves, `caller` calls it.
round() {
  local engine=${!1}/banda caller=${!2}/banda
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

  local status
  status=$("$caller" status) || fail "the $2 banda opens no session with the $1 engine: $status"
  echo "a session: $(field version <<<"$status") serves"

  local made project tasks
  made=$("$caller" call projects.create "{\"name\":\"Work $1\"}" 2>&1) ||
    fail "projects.create was refused: $made"
  project=$(field id <<<"$made")
  [[ -n $project ]] || fail "projects.create named no Project: $made"
  tasks=$("$caller" call agents.tasks '{}' --project "$project" 2>&1) ||
    fail "agents.tasks was refused: $tasks"
  grep -q '"tasks"' <<<"$tasks" || fail "agents.tasks listed no Tasks: $tasks"
  echo "a Project made and its Tasks listed"

  local lacking said code=0
  lacking=$(comm -23 <(methods "$caller") <(methods "$engine") | head -1)
  if [[ -z $lacking ]]; then
    echo "the $1 engine has every method the $2 banda has"
  else
    said=$("$caller" call "$lacking" '{}' --project "$project" 2>&1) || code=$?
    ((code != 0)) || fail "$lacking, which the $1 engine has not, was answered: $said"
    if [[ $1 == old ]]; then
      # The newer caller says which Banda to update.
      grep -q "update Banda" <<<"$said" ||
        fail "$lacking, which the $1 engine has not, was refused without saying which Banda to update: $said"
    else
      # A method of the Stable's this engine has not: one gone, which the
      # Stable's windows still call.
      fail "$lacking, which the old banda calls, is gone from the new engine: $said"
    fi
    echo "$lacking is refused: $said"
  fi

  "$engine" stop --force
  code=0
  wait "$served" || code=$?
  served=
  ((code == 0)) || fail "banda serve ended with $code: $(cat "$HOME/$1.out")"
}

round old new
round new old
step "Done"
