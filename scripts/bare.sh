#!/usr/bin/env bash
# Runs the Node Banda carries for Linux on a bare Ubuntu, as a fresh server
# is: ci/Dockerfile's, in a container with no network and nothing
# installed. A Node that needs a library Ubuntu does not bring starts no
# Agent there (scripts/node.mjs).
#
#   scripts/bare.sh <folder>
#
# <folder> holds `node/node`, as target/node/linux-x64 once
# scripts/node.mjs filled it, which ci.yml's `server` runs; or it is the
# folder scripts/package.sh packed into, as release.yml's Linux pack runs
# it: then the engine bundle's Node and the AppImage's run, each with
# Claude Code's adapter beside it. It needs docker.
set -euo pipefail

image=$("$(dirname "$0")/../ci/ubuntu.sh")
if [[ -x $1/node/node ]]; then
  folders=("$(realpath "$1")")
else
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  mkdir "$work/bundle" "$work/app"
  tar -xzf "$1"/*-engine-linux-*.tar.gz -C "$work/bundle"
  app=$(realpath "$1"/*.AppImage)
  (cd "$work/app" && "$app" --appimage-extract >/dev/null)
  folders=("$work/bundle" "$work/app/squashfs-root/resources")
fi

# Claude Code's adapter answers ACP's first request with no Agent's CLI
# there; Codex's looks for its CLI first.
hello='{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}'
for folder in "${folders[@]}"; do
  echo "== $folder"
  docker run --rm --network none -e "HELLO=$hello" -v "$folder:/banda:ro" "$image" bash -euc '
    /banda/node/node --version
    [[ -d /banda/adapters ]] || exit 0
    coproc /banda/node/node /banda/adapters/claude-agent-acp.mjs
    echo "$HELLO" >&"${COPROC[1]}"
    said=
    read -t 60 -r said <&"${COPROC[0]}" || true
    echo "the adapter says: ${said:0:200}"
    [[ $said == *\"protocolVersion\":1* ]]
  '
done
