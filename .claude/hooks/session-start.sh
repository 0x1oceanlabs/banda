#!/bin/bash
# Sets up a Claude Code cloud session for Banda, so its checks run as CI
# runs them (scripts/check.sh, ci/README.md): the Node CI pins, pnpm's
# packages and Electron, the crates, bubblewrap for the fence's tests, and
# a user who is not root for the tests that refuse root. Each install runs
# only when what decides it has changed, so a resumed session starts at once.
set -euo pipefail

# Only in a cloud session: a Person's machine has its own setup.
[[ "${CLAUDE_CODE_REMOTE:-}" == "true" ]] || exit 0

cd "${CLAUDE_PROJECT_DIR:-$(dirname "$0")/../..}"
# apt-get and useradd, wherever the session's PATH leaves them out.
export PATH="$PATH:/usr/local/sbin:/usr/sbin:/sbin"

# The Node CI runs on, from the one place that pins it. The image's Node is
# older, and its WebSocket never closes after a refused connection, which
# hangs the contract's and the window's tests of an engine that is away.
node_version=$(sed -n 's/^ARG NODE_VERSION=//p' ci/Dockerfile)
node_dir=/opt/node-$node_version
if [[ ! -x $node_dir/bin/node ]]; then
  work=$(mktemp -d)
  tarball=node-v$node_version-linux-x64.tar.xz
  curl -fsSL --retry 3 -o "$work/$tarball" "https://nodejs.org/dist/v$node_version/$tarball"
  curl -fsSL --retry 3 -o "$work/SHASUMS256.txt" "https://nodejs.org/dist/v$node_version/SHASUMS256.txt"
  (cd "$work" && grep " $tarball\$" SHASUMS256.txt | sha256sum --check --status -)
  mkdir -p "$node_dir.part"
  tar -xJf "$work/$tarball" -C "$node_dir.part" --strip-components=1
  mv "$node_dir.part" "$node_dir"
  rm -rf "$work"
fi
export PATH="$node_dir/bin:$PATH"
[[ -z "${CLAUDE_ENV_FILE:-}" ]] || echo "export PATH=\"$node_dir/bin:\$PATH\"" >>"$CLAUDE_ENV_FILE"

# package.json's pnpm, for this Node.
pnpm_version=$(node -p 'require("./package.json").packageManager.split("@")[1]')
if [[ "$(pnpm -v 2>/dev/null || true)" != "$pnpm_version" ]]; then
  npm install -g --silent "pnpm@$pnpm_version"
fi

# bubblewrap, which the fence's tests use (ci.yml's `fence` part).
if ! command -v bwrap >/dev/null; then
  apt-get update -q
  apt-get install -y -q --no-install-recommends bubblewrap
fi

# A user who is not root: the session runs as root, where the fence refuses
# to hold and the engine's tests of child processes see the kernel's own,
# whose process group is 0. Run those tests' binaries as this user:
#   runuser -u dev -- target/debug/deps/<test binary> [filter]
id dev >/dev/null 2>&1 || useradd -m dev

# pnpm's packages and Electron's binary, as check.sh fetches them.
hashes=node_modules/.session-start.sha256
if ! sha256sum --check --status "$hashes" 2>/dev/null; then
  rm -f "$hashes"
  pnpm install --frozen-lockfile
  pnpm --filter @banda/desktop exec install-electron
  {
    sha256sum .claude/hooks/session-start.sh ci/Dockerfile package.json pnpm-lock.yaml pnpm-workspace.yaml
    git ls-files -z '*/patches/*.patch' | xargs -0 sha256sum
  } >"$hashes" || rm -f "$hashes"
fi

# The crates and the pinned toolchain (rust-toolchain.toml). Some tests run
# `cargo tree --offline`, which needs every crate fetched, those of other
# targets too.
crate_hashes=target/.session-start.sha256
if ! sha256sum --check --status "$crate_hashes" 2>/dev/null; then
  rm -f "$crate_hashes"
  cargo fetch --quiet
  mkdir -p target
  sha256sum .claude/hooks/session-start.sh Cargo.lock rust-toolchain.toml >"$crate_hashes" || rm -f "$crate_hashes"
fi
