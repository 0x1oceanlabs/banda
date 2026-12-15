#!/usr/bin/env bash
# Builds a branch and opens a Banda window from it to click through, beside
# the Banda you work in and beside the trials of other branches.
#
#   scripts/try.sh [OPTIONS] [TREE]
#
# TREE is a checkout or worktree, or the slug of one in ../banda-worktrees;
# without it, the tree this script is in. Each tree gets a trial of its own
# under ~/.local/state/banda-trial/<slug>: its Projects, settings and logs,
# so it never touches Banda, Banda Dev or Banda Local, and two trials run
# at once (ADR 0033: BANDA_ROOT, BANDA_DATA, BANDA_STATE and BANDA_CONFIG
# move each folder, and the window's lock follows the state folder).
#
# It runs the fake agent by default, so a trial costs no tokens. The
# trial's Projects and its history stay between runs. A window of the trial
# that still runs closes first, so the new build is the one shown. The
# window serves CDP, which scripts/drive.mjs drives: an Agent sees and
# works what it built. On Linux the window runs in a systemd user unit of
# its own, banda-trial-<slug>.scope (scripts/local.sh), and with --detach
# in a session of its own too: so it lives and dies apart from the Agent
# that started it (ADR 0086, decision 7).
#
#   --real        the engine offers Claude Code and Codex, as Banda does
#   --github      the trial's engine has gh's sign-in, as Banda's does:
#                 without it, its engine and the gh it runs are signed out,
#                 so no Pane driven in it writes to GitHub as the Person
#                 (#3661); its terminals' git and gh are the machine's
#   --fresh       forget the trial's Projects and settings first
#   --no-build    start what was built last, without building
#   --hidden      no window on the screen, nor its notices and sounds: it
#                 draws on a screen of its own, for an Agent (Linux)
#   --detach      start in the background and come back once the window
#                 runs; what it prints goes to the trial's run.log
#   --stop        close the trial's window and stop
#   --list        the trials there are, and which run
#   --forget      remove the trial of TREE and stop
#
# CARGO_TARGET_DIR shared by every tree saves the dependencies' build:
#   export CARGO_TARGET_DIR=~/.cache/banda-target
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
# The main checkout, which the worktrees are beside (AGENTS.md).
main=$(dirname "$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)")
worktrees=$(dirname "$main")/banda-worktrees
# drive.mjs finds the trials where this script keeps them.
export BANDA_TRIALS=${BANDA_TRIALS:-${XDG_STATE_HOME:-$HOME/.local/state}/banda-trial}
trials=$BANDA_TRIALS

fail() { echo "try.sh: $*" >&2; exit 2; }
step() { printf '\n== %s\n' "$*"; }

real=0 github=0 fresh=0 build=1 hidden=0 detach=0 stop=0 list=0 forget=0 tree=
for arg in "$@"; do
  case "$arg" in
    --real) real=1 ;;
    --github) github=1 ;;
    --fresh) fresh=1 ;;
    --no-build) build=0 ;;
    --hidden) hidden=1 ;;
    --detach) detach=1 ;;
    --stop) stop=1 ;;
    --list) list=1 ;;
    --forget) forget=1 ;;
    -h | --help) sed -n '2,/^set -/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    -*) fail "unknown option $arg (see --help)" ;;
    *) [[ -z $tree ]] || fail "one tree at a time"; tree=$arg ;;
  esac
done

# The trial's window runs while Chromium holds its profile's lock, a link
# to <host>-<pid>. A window started behind Banda's fence, or outside it
# from behind, runs in another PID namespace, whose number names none
# here: its port, on the loopback both share, says it runs.
running() {
  local lock port
  lock=$(readlink "$1/state/window/SingletonLock" 2>/dev/null) || return 1
  port=$(head -n 1 "$1/state/window/DevToolsActivePort" 2>/dev/null) || port=
  if [[ $port =~ ^[0-9]+$ ]] && (: <"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
    return 0
  fi
  kill -0 "${lock##*-}" 2>/dev/null
}
# Whether a window can show on this screen: behind Banda's fence an Agent
# has no display, and runs its trial --hidden (ADR 0083).
shown() {
  [[ $(uname -s) == Linux ]] || return 0
  local wayland=${WAYLAND_DISPLAY:-} x=${DISPLAY:-}
  if [[ -n $wayland ]]; then
    [[ $wayland == /* ]] || wayland=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/$wayland
    [[ -S $wayland ]] && return 0
  fi
  [[ -n $x ]] || return 1
  # A display on another host goes over the network.
  [[ $x == :* ]] || return 0
  x=${x#:}
  [[ -S /tmp/.X11-unix/X${x%%.*} ]]
}
# Closes it as the Person does, so main stops the engine: a signal would
# leave a crash behind. Then what is left of it goes with its unit.
close() {
  if running "$trial"; then
    node "$here/scripts/drive.mjs" --trial "$slug" close
    local tries=40
    while running "$trial"; do
      ((--tries)) || fail "the window of $slug did not close"
      sleep 0.25
    done
  fi
  sweep
}
# The trial's unit ends with its last process. One still there 5 s after
# the window closed is stopped, which ends what it holds: the helpers of a
# window that crashed, say. Stopped while the window runs, it would crash
# it (scripts/local.sh).
sweep() {
  local tries=20
  while systemctl --user is-active --quiet "$unit.scope" 2>/dev/null; do
    ((--tries)) || break
    sleep 0.25
  done
  ((tries)) && return
  echo "Stopping what is left of the trial in $unit.scope."
  # It may have ended since.
  systemctl --user stop "$unit.scope" 2>/dev/null || true
}

if ((list)); then
  shopt -s nullglob
  listed=("$trials"/*/)
  ((${#listed[@]})) || echo "No trials yet."
  for each in "${listed[@]}"; do
    running "$each" && echo "$(basename "$each")  (runs)" || basename "$each"
  done
  exit 0
fi
((hidden)) && [[ $(uname -s) != Linux ]] && fail "--hidden is for Linux"
if ! ((hidden || stop || forget)) && ! shown; then
  fail "no screen to show the window on here, as behind Banda's fence: run with --hidden, or ask the Person to run it in a terminal Pane"
fi

# The tree: a path, a slug, or this one.
if [[ -z $tree ]]; then
  tree=$here
elif [[ -d $tree ]]; then
  tree=$(cd "$tree" && pwd)
elif [[ -d $worktrees/$tree ]]; then
  tree=$worktrees/$tree
else
  fail "no tree $tree (a path, or a slug in $worktrees)"
fi
# The window's folder. A branch not moved to ADR 0062's folders yet has it
# where it was (decision 11).
for desktop in {client,app}/desktop; do
  [[ -f $tree/$desktop/package.json ]] && break
done
[[ -f $tree/$desktop/package.json ]] || fail "$tree is not a Banda checkout"
slug=$(basename "$tree")
trial=$trials/$slug
# A unit's name takes letters, digits and _.:- only.
unit=banda-trial-${slug//[^A-Za-z0-9_.:-]/_}

((stop || forget || fresh)) && close
((stop)) && exit 0
((forget || fresh)) && rm -rf "$trial"
if ((forget)); then
  echo "Forgot the trial of $slug."
  exit 0
fi

# The window's lock is a unix socket in the state folder, which has a short
# limit on Linux (108 bytes).
((${#trial} < 70)) || fail "the path $trial is too long for the window's socket; set BANDA_TRIALS to a shorter one"

cd "$tree"
target=${CARGO_TARGET_DIR:-$tree/target}

if ((build)); then
  step "The engine, and the fake agent"
  cargo build --bin banda --bin banda-fake-agent
  # The trial has the engine of the last build, not the shared target's,
  # which another tree's build replaces.
  mkdir -p "$trial/bin"
  cp -f "$target/debug/banda" "$target/debug/banda-fake-agent" "$trial/bin/"

  step "The page and the window"
  # Install when a package's list changed since the last install.
  if [[ ! -d node_modules || pnpm-lock.yaml -nt node_modules/.modules.yaml ]]; then
    pnpm install --frozen-lockfile --silent
  fi
  pnpm --filter @banda/desktop exec install-electron
  pnpm --filter @banda/web build
  (cd "$desktop" && node build.mjs)
fi
[[ -x $trial/bin/banda ]] || fail "nothing built for $slug yet: run without --no-build"

mkdir -p "$trial"/{root,data,state,config}
if ((real)); then
  rm -f "$trial/config/harnesses.toml"
elif [[ ! -f $trial/config/harnesses.toml ]]; then
  cat >"$trial/config/harnesses.toml" <<EOF
[[harness]]
id = "fake"
name = "Fake AI"
command = "$trial/bin/banda-fake-agent"
EOF
fi

# The trial's own `banda`, for an Agent's shell: every folder the window is
# started with, and not the pass of the engine the Agent runs in. With
# BANDA_STATE alone it reaches the trial's engine and writes the settings
# of every Banda Local on the machine (#1737).
cat >"$trial/banda" <<EOF
#!/bin/sh
exec env -u BANDA_TOKEN -u BANDA_ENGINE \\
  BANDA_ROOT='$trial/root' BANDA_DATA='$trial/data' BANDA_STATE='$trial/state' \\
  BANDA_CONFIG='$trial/config' BANDA_CACHE='$trial/cache' \\
  '$trial/bin/banda' "\$@"
EOF
chmod +x "$trial/banda"

# A window of the trial from the last build.
close

step "Banda Local from $slug"
echo "Its things: $trial"
cd "$desktop"
# Started from an AppImage's terminal (Banda Dev's, T3 Code's), the shell
# carries that AppImage's variables, and the window would list and update
# that one as itself (entry.ts, update.ts). T3 Code's makes Electron Node.
unset APPIMAGE APPDIR ARGV0 OWD ELECTRON_RUN_AS_NODE
export BANDA_ROOT=$trial/root BANDA_DATA=$trial/data BANDA_STATE=$trial/state \
  BANDA_CONFIG=$trial/config BANDA_CACHE=$trial/cache BANDA_PROGRAM=$trial/bin/banda
# gh signed out, unless asked: no token in a variable, and a gh folder of
# the trial's own, empty, so the engine (kernel/system/src/gh.rs) and the
# gh it runs for Pulls and Problems find no sign-in. gh's `auth` commands
# still read the keyring, where the trial reaches one: a terminal's git.
# A test's engine is kept so too (client/desktop/e2e/window.ts, signedOut).
if ! ((github)); then
  unset GH_TOKEN GITHUB_TOKEN GH_ENTERPRISE_TOKEN GITHUB_ENTERPRISE_TOKEN
  mkdir -p "$trial/gh"
  export GH_CONFIG_DIR=$trial/gh
fi
# Chromium writes the port it took in the window's profile, for drive.mjs.
port=$trial/state/window/DevToolsActivePort
rm -f "$port"
flags=(--remote-debugging-port=0)
if ((hidden)); then
  flags+=(--ozone-platform=headless --ozone-override-screen-size=1600,1000 --mute-audio)
  # The notices go to a list, as the end-to-end tests' do.
  export BANDA_DESKTOP=recorded
fi
window=("$here/scripts/local.sh" --unit "$unit" . "${flags[@]}")
((detach)) || exec "${window[@]}"

# Its own session, so it outlives the shell that started it.
$(command -v setsid) nohup "${window[@]}" >"$trial/run.log" 2>&1 </dev/null &
started=$! waited=0
until [[ -f $port ]] && running "$trial"; do
  if ! kill -0 "$started" 2>/dev/null; then
    tail -n 20 "$trial/run.log" >&2
    fail "the window stopped as it started: $trial/run.log"
  fi
  ((++waited < 120)) || fail "the window did not start in 30 s: $trial/run.log"
  sleep 0.25
done
node "$here/scripts/drive.mjs" --trial "$slug" started
cat <<EOF
Drive it: scripts/drive.mjs --trial $slug shot (--help)
Its banda: $trial/banda
Its logs: $trial/state/logs/{window,engine}.log, and $trial/run.log
Close it: scripts/try.sh --stop $slug
EOF
