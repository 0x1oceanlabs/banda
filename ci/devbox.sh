#!/usr/bin/env bash
# The CI runners on devbox, on CI's own rootless engine (ci/README.md). Run
# from a checkout of main by an operator with sudo.
set -euo pipefail

usage() {
  cat <<'USAGE'
usage: ci/devbox.sh compose ARGS... | docker ARGS... | apparmor

  compose  `docker compose -f compose.yaml ARGS…` as banda-ci, against its
           engine, from a copy of ci/ in banda-ci's home (the operator's
           checkout is not readable by banda-ci). RUNNER_TOKEN is passed
           through for a first start.
  docker   `docker ARGS…` as banda-ci against its engine.
  apparmor writes and loads /etc/apparmor.d/banda-dev-electron: the
           Electron of every checkout here may use user namespaces, which
           Chromium's sandbox needs and this system keeps from a program
           with no profile (kernel.apparmor_restrict_unprivileged_userns),
           so the window's tests run (#3606). The browser's own,
           banda-dev-browser, is Banda Dev's: `banda browser setup`.
USAGE
}

ci_user=banda-ci
prefix=/opt/banda-ci/docker-29.7.2
here=$(cd "$(dirname "$0")" && pwd)
home=$(getent passwd "$ci_user" | cut -d: -f6)

# Runs a command as banda-ci with its user manager's environment and engine.
as_ci() {
  local uid; uid=$(id -u "$ci_user")
  sudo -u "$ci_user" --preserve-env=RUNNER_TOKEN \
    env -C "$home" XDG_RUNTIME_DIR="/run/user/$uid" \
        DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \
        DOCKER_HOST="unix:///run/user/$uid/docker.sock" PATH="$prefix/bin:/usr/local/bin:/usr/bin:/bin" \
    "$@"
}

compose() {
  sudo rsync -a --delete --chown="$ci_user:$ci_user" "$here/" "$home/runners/"
  as_ci docker compose -f runners/compose.yaml "$@"
}

# The one profile no Banda writes; nothing else is changed, and the
# system-wide restriction stays on.
apparmor() {
  local file=/etc/apparmor.d/banda-dev-electron
  sudo tee "$file" >/dev/null <<'PROFILE'
# Lets the Electron that Banda's checkouts run for their tests and trials
# (node_modules/electron) use user namespaces, which Chromium's sandbox
# needs and Ubuntu's AppArmor keeps from programs it has no profile for.
# Nothing else is changed: the system-wide restriction stays on. Written
# by ci/devbox.sh apparmor.

abi <abi/4.0>,
include <tunables/global>

profile banda-dev-electron /{work,home/*}/**/node_modules/electron/dist/electron flags=(unconfined) {
  userns,

  include if exists <local/banda-dev-electron>
}
PROFILE
  sudo apparmor_parser -r "$file"
}

case ${1:-} in apparmor) apparmor; exit ;; esac
[ -x "$prefix/bin/docker" ] || { echo "devbox.sh: no CI engine at $prefix (ci/README.md)" >&2; exit 1; }
case ${1:-} in
  compose) shift; compose "$@" ;;
  docker) shift; as_ci docker "$@" ;;
  -h|--help) usage ;;
  *) usage >&2; exit 2 ;;
esac
