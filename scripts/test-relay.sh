#!/usr/bin/env bash
# A relay of your own for trials on two machines (docs/trials-on-two-machines.md):
# iroh-relay at the version Banda's relay runs, over plain HTTP on this
# machine's tailnet address, so two trials reach each other through it
# with no tailscale serve, and relay.banda.so and its list stay untouched.
#
#   scripts/test-relay.sh start [--list]   build it once a version, start it, print its address
#   scripts/test-relay.sh allow KEY        put KEY on its list, and restart it
#   scripts/test-relay.sh deny KEY         take KEY off its list, and restart it
#   scripts/test-relay.sh status           its address, access and list
#   scripts/test-relay.sh stop             stop it
#
# It lets everyone in, or with --list only the keys on its list, as
# relay.banda.so does: a machine by its host key, a device by its device
# key. KEY is hex, as a refusal shows it, or base64url, as `banda status`
# says a host key. iroh-relay reads its list only at start, so allow and
# deny restart it: for some 20 s the machines come back to it (#2811).
#
# Its folder is ~/.local/state/banda-test-relay; BANDA_TEST_RELAY moves
# it. BANDA_TEST_RELAY_ADDRESS is where it listens, the machine's tailnet
# IPv4 and port 43340 unless given.
set -euo pipefail

home=${BANDA_TEST_RELAY:-$HOME/.local/state/banda-test-relay}
mkdir -p "$home"
keys=$home/keys
touch "$keys"

die() { echo "test-relay: $*" >&2; exit 1; }

# The version infra/relay runs, read from the image its compose.yaml pins.
compose=$(dirname "$0")/../infra/relay/compose.yaml
version=$(sed -n 's/.*iroh-relay:v\([0-9.]*\)@.*/\1/p' "$compose")
[ -n "$version" ] || die "no iroh-relay version in $compose"
relay=$home/$version/bin/iroh-relay

address() {
  if [ -n "${BANDA_TEST_RELAY_ADDRESS:-}" ]; then echo "$BANDA_TEST_RELAY_ADDRESS"; return; fi
  local ip
  ip=$(tailscale ip -4 2>/dev/null | head -1) || true
  [ -n "$ip" ] || die "no tailnet address here: set BANDA_TEST_RELAY_ADDRESS=ip:port"
  echo "$ip:43340"
}

# A key in hex, from hex or base64url.
hex() {
  local key=$1
  if [[ $key =~ ^[0-9a-fA-F]{64}$ ]]; then echo "${key,,}"; return; fi
  local padded=$key
  while [ $(( ${#padded} % 4 )) -ne 0 ]; do padded+="="; done
  local out
  out=$(printf '%s' "$padded" | basenc --base64url -d 2>/dev/null | od -An -tx1 | tr -d ' \n') || true
  [ ${#out} -eq 64 ] || die "$key is not a key in hex or base64url"
  echo "$out"
}

running() { [ -f "$home/pid" ] && kill -0 "$(cat "$home/pid")" 2>/dev/null; }

config() {
  local access
  if [ "$(cat "$home/access" 2>/dev/null)" = list ]; then
    access="{ allowlist = [$(sed 's/.*/"&"/' "$keys" | paste -sd, -)] }"
  else
    access='"everyone"'
  fi
  cat > "$home/relay.toml" <<EOF
http_bind_addr = "$(cat "$home/address")"
enable_quic_addr_discovery = false
enable_metrics = false
access = $access
EOF
}

up() {
  config
  setsid nohup "$relay" --dev -c "$home/relay.toml" >> "$home/relay.log" 2>&1 < /dev/null &
  echo $! > "$home/pid"
  sleep 1
  running || die "it did not start: $home/relay.log says why"
  echo "http://$(cat "$home/address")"
}

down() {
  if running; then kill "$(cat "$home/pid")"; fi
  rm -f "$home/pid"
}

case ${1:-} in
  start)
    [ -x "$relay" ] || {
      echo "test-relay: building iroh-relay $version once" >&2
      cargo install -q --locked iroh-relay --version "$version" --features server --root "$home/$version"
    }
    if [ "${2:-}" = --list ]; then echo list > "$home/access"; else echo everyone > "$home/access"; fi
    address > "$home/address"
    down
    up
    ;;
  allow | deny)
    [ -n "${2:-}" ] || die "$1 needs a key"
    key=$(hex "$2")
    grep -vx "$key" "$keys" > "$keys.new" || true
    [ "$1" = deny ] || echo "$key" >> "$keys.new"
    mv "$keys.new" "$keys"
    [ -f "$home/address" ] || die "start it first"
    down
    up
    ;;
  status)
    if running; then echo "runs at http://$(cat "$home/address"), access: $(cat "$home/access")"; else echo "stopped"; fi
    sed 's/^/listed: /' "$keys"
    ;;
  stop) down; echo "stopped" ;;
  *) sed -n '2,23p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
