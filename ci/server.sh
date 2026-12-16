#!/usr/bin/env bash
# The engine on a server (P2-1, #2568): `banda serve` in a plain container,
# with no D-Bus, display, keyring, user manager or window, and a smoke by
# the protocol through `banda` as a script uses it: a Project is added, a
# message is sent to the fake agent, the Task is followed to its turn's
# end, and the engine stops as asked. What the engine logged as it went,
# its warnings and errors, is printed after, and in CI goes to the job's
# summary: what a server lacks (the plan's B14).
#
#   ci/server.sh <folder>   the folder holds `banda` and `banda-fake-agent`
#                           (`cargo build -p banda -p banda-fake-agent`)
#
# The container is ci/Dockerfile's Ubuntu, as it is, run with docker or
# podman. It comes by its digest from the first that gives it of three
# registries that hold Docker's official images: Docker Hub is the last, as
# it refused the login GitHub's runners share, and the merge queue stood.
# BANDA_SERVER_IMAGE names another image, for programs built where that
# Ubuntu's glibc is too old. Inside it the script runs again as
# `ci/server.sh --inside`, as a user with no login, from a home of its own.
set -euo pipefail

if [[ ${1:-} != --inside ]]; then
  [[ -x ${1:-}/banda && -x $1/banda-fake-agent ]] || {
    echo "usage: ci/server.sh <folder with banda and banda-fake-agent>" >&2
    exit 2
  }
  programs=$(cd "$1" && pwd)
  here=$(cd "$(dirname "$0")" && pwd)
  if docker info >/dev/null 2>&1; then
    runtime=docker
  elif command -v podman >/dev/null; then
    runtime=podman
  else
    echo "ci/server.sh: no docker answers here, and no podman" >&2
    exit 2
  fi
  image=${BANDA_SERVER_IMAGE:-}
  if [[ -z $image ]]; then
    ubuntu=$(sed -n 's/^FROM //p' "$here/Dockerfile" | head -1)
    for from in public.ecr.aws/docker mirror.gcr.io docker.io; do
      image=$from/library/$ubuntu
      "$runtime" pull --quiet "$image" && break
    done
  fi
  # What it says for the job's summary, which the container cannot reach.
  said=$(mktemp -d)
  chmod 777 "$said"
  trap 'rm -rf "$said"' EXIT
  # A user of no name, as a server's service runs; the programs and this
  # script read-only. No init, no systemd, no D-Bus: the image has none.
  "$runtime" run --rm --user 1000:1000 --env HOME=/tmp/home \
    --volume "$programs/banda:/opt/banda/banda:ro" \
    --volume "$programs/banda-fake-agent:/opt/banda/banda-fake-agent:ro" \
    --volume "$here/server.sh:/opt/banda/server.sh:ro" \
    --volume "$said:/said" \
    "$image" bash /opt/banda/server.sh --inside
  [[ -z ${GITHUB_STEP_SUMMARY:-} ]] || cat "$said/summary.md" >>"$GITHUB_STEP_SUMMARY"
  exit 0
fi

# Inside the container from here.
banda=/opt/banda/banda
mkdir -p "$HOME"
cd "$HOME"
started=$SECONDS
step() { printf '\n== %s (%ss)\n' "$*" $((SECONDS - started)); }
fail() {
  echo "ci/server.sh: $*" >&2
  echo "-- the engine's log:" >&2
  cat "$log" >&2 || true
  exit 1
}

step "Which banda"
$banda --version
case "$($banda --version | head -1)" in
  "Banda Dev "*) folder=banda-dev ;;
  "Banda Local "*) folder=banda-local ;;
  *) folder=banda ;;
esac
state=$HOME/.local/state/$folder
log=$state/logs/engine.log

# The fake agent is this machine's one Harness, as in engine/tests.
mkdir -p "$HOME/.config/$folder"
cat >"$HOME/.config/$folder/harnesses.toml" <<EOF
[[harness]]
id = "fake"
name = "Fake"
command = "/opt/banda/banda-fake-agent"
EOF

step "banda serve"
$banda serve >"$HOME/serve.out" 2>&1 &
engine=$!
for _ in $(seq 120); do
  [[ -f $state/engine.json ]] && break
  kill -0 $engine 2>/dev/null || fail "banda serve ended: $(cat "$HOME/serve.out")"
  sleep 0.5
done
[[ -f $state/engine.json ]] || fail "banda serve said nowhere it listens in a minute"
$banda status

# An answer's field, by name, with no jq: the image has none.
field() { grep -o "\"$1\":\"[^\"]*\"" | head -1 | cut -d'"' -f4; }

step "A Project"
project=$($banda call projects.create '{"name":"Work"}' | field id)
[[ -n $project ]] || fail "projects.create named no Project"
echo "project $project"

step "A message to the fake agent, followed to its turn's end"
$banda follow --project "$project" --module agents >"$HOME/follow.jsonl" &
follow=$!
task=$($banda call agents.send '{"harness":"fake","text":"hello"}' --project "$project" | field task)
[[ -n $task ]] || fail "agents.send named no Task"
for _ in $(seq 120); do
  grep -q '"kind":"turn.ended"' "$HOME/follow.jsonl" && break
  sleep 0.5
done
kill $follow
grep -q '"kind":"turn.ended"' "$HOME/follow.jsonl" || fail "the turn did not end in a minute: $(cat "$HOME/follow.jsonl")"
grep -o '"kind":"[a-z_]*\.[a-z_.]*"' "$HOME/follow.jsonl" | cut -d'"' -f4 | uniq | paste -sd' '
$banda call agents.task "{\"thread\":\"$task\"}" --project "$project" | grep -q 'You said: hello' ||
  fail "the Task holds no reply"
echo "the fake agent answered: You said: hello"

step "banda stop"
$banda stop --force
code=0
wait $engine || code=$?
((code == 0)) || fail "banda serve ended with $code: $(cat "$HOME/serve.out")"
[[ ! -f $state/engine.json ]] || fail "engine.json is left after the engine stopped"
echo "the engine stopped"

# What the engine warned of, or failed at, on a computer with no desktop.
step "What the engine logged as warnings and errors"
said=$(grep -E ' (WARN|ERROR) ' "$log" | sed -E 's/^[^ ]+ +//' | sort | uniq -c | sort -rn || true)
echo "${said:-nothing}"
{
  echo "### The engine on a server: what it logged as warnings and errors"
  echo
  if [[ -n $said ]]; then
    echo '```'
    echo "$said"
    echo '```'
  else
    echo "Nothing."
  fi
} >/said/summary.md
step "Done"
