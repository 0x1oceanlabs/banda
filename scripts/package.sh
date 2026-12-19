#!/usr/bin/env bash
# Packs Banda into an app (ADR 0033, step 2): the engine, the page and the
# window, in client/desktop/dist/<channel>/; beside it, on Linux and macOS, the engine
# alone (scripts/engine.mjs).
#
#   scripts/package.sh [stable|dev|local]
#
# BANDA_VERSION names the version, a release's MAJOR.N.0 (ADR 0092,
# decision 5); unset, it is Banda Local's, 0.0.0-local, below every release. On Linux, an AppImage; on macOS, a zip of the
# app for Apple silicon, signed ad hoc, or with the Developer ID and
# notarized where release.yml gives them (#3095); on Windows, under Git Bash, a
# per-user installer for x64, unsigned (ADR 0090, step 5).
set -euo pipefail
cd "$(dirname "$0")/.."

# The Developer ID's certificate and the notary's key reach electron-builder
# alone, which signs: kept unexported, no build script or test the pack runs
# sees them. APPLE_API_KEY is the notary's .p8 by its path, as
# electron-builder reads it; BANDA_NOTARY_KEY, by its text (release.yml),
# is written to a file only while electron-builder runs.
SIGNING=(CSC_LINK CSC_KEY_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER BANDA_NOTARY_KEY)
export -n "${SIGNING[@]}"

export BANDA_CHANNEL=${1:-local}
export BANDA_VERSION=${BANDA_VERSION:-0.0.0-local}
# A release says the commit it is packed from, and that commit's date, in
# UTC, so packing it again says the same (ADR 0092, decision 5): `banda
# --version` says them beside the version. Banda Local says neither: its
# tree may hold more than its commit, and its build id tells it apart.
BANDA_COMMIT=
BANDA_DATE=
if [[ $BANDA_CHANNEL != local ]]; then
  BANDA_COMMIT=$(git rev-parse HEAD)
  BANDA_DATE=$(TZ=UTC0 git log -1 --date=format-local:%Y-%m-%d --format=%cd)
fi
export BANDA_COMMIT BANDA_DATE
dist=client/desktop/dist/$BANDA_CHANNEL
echo "== Banda $BANDA_VERSION ($BANDA_CHANNEL) ${BANDA_COMMIT:0:7} $BANDA_DATE"

# On macOS, the engine's line tables (Cargo.toml) stay in the objects it is
# linked from, unless they are packed beside it, as banda.dSYM, which the
# app carries.
if [[ $(uname) == Darwin ]]; then
  export CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO=packed
fi
programs=(--bin banda --bin banda-update)
# On Windows, the card the installer shows (installer.nsh).
if [[ ${OS:-} == Windows_NT ]]; then
  programs+=(--bin banda-setup)
fi
cargo build --release "${programs[@]}"
pnpm install --frozen-lockfile --silent
# The app carries the licenses of what it is built from (ADR 0038). On
# Windows it also carries a Node, which runs the adapters there (ADR 0090,
# decision 5), and elsewhere the engine bundle does: pinned, checked, and
# in the notices; MSVC writes the engine's line tables beside it, as
# banda.pdb.
licenses=(--notices target/release/THIRD-PARTY-NOTICES.txt)
if [[ ${OS:-} == Windows_NT ]]; then
  # The engine and the installer's card link Microsoft's C runtime in
  # (.cargo/config.toml): one that needs VCRUNTIME140.dll would not start
  # where none is installed.
  for program in banda banda-setup; do
    if grep -qai vcruntime140 "target/release/$program.exe"; then
      echo "package.sh: $program.exe needs VCRUNTIME140.dll" >&2
      exit 1
    fi
  done
  platform=win-x64
  node scripts/node.mjs "$platform"
  licenses+=(--node "target/node/$platform")
else
  # Elsewhere the engine bundle carries a Node (scripts/engine.mjs, ADR
  # 0119 step 1b), and so the notices name it: the app's, which the bundle
  # takes as they are.
  platform=$(node -p 'process.platform + "-" + process.arch')
  node scripts/node.mjs "$platform"
  licenses+=(--node "target/node/$platform")
fi
node scripts/licenses.mjs "${licenses[@]}"
pnpm --filter @banda/desktop build
(
  for name in "${SIGNING[@]}"; do
    [[ -z ${!name:-} ]] || export "$name"
  done
  if [[ -n ${BANDA_NOTARY_KEY:-} ]]; then
    notary=$(mktemp -d)
    trap 'rm -rf "$notary"' EXIT
    printf '%s' "$BANDA_NOTARY_KEY" >"$notary/key.p8"
    export APPLE_API_KEY=$notary/key.p8
    unset BANDA_NOTARY_KEY
  fi
  pnpm --filter @banda/desktop exec electron-builder --config electron-builder.config.mjs --publish never
)

# electron-builder only warns when a resource it was told to pack is
# missing: an app without the adapters it carries (ADR 0059), without the
# driver of its Agents' Chromium and the Playwright it loads (ADR 0132), or on
# Windows without its engine, the engine's line tables or its Node, stops
# here.
resources=$(find "$dist" -maxdepth 4 -type d \
  \( -path '*-unpacked/resources' -o -path '*.app/Contents/Resources' \) -print -quit)
carried=(adapters/claude-agent-acp.mjs adapters/codex-acp.mjs
  browser-driver/browser-driver.mjs
  browser-driver/node_modules/playwright-core/package.json)
if [[ ${OS:-} == Windows_NT ]]; then
  carried+=(banda.exe banda-update.exe banda.pdb node/node.exe)
else
  carried+=(banda-update)
fi
for file in "${carried[@]}"; do
  if [[ ! -s ${resources:-/nowhere}/$file ]]; then
    echo "package.sh: the app carries no $file" >&2
    exit 1
  fi
done

# The engine alone, for a machine with no window and for each machine's
# engine to update itself (ADR 0119, decision 5). Not on Windows yet, whose
# engine is no service (ADR 0090).
bundle=
if [[ ${OS:-} != Windows_NT ]]; then
  node scripts/engine.mjs "$resources"
  bundle=$(find "$PWD/$dist" -maxdepth 1 -name "*-$BANDA_VERSION-engine-*.tar.gz" -print -quit)
fi

# The window makes its own copy of the engine it was packed with, and
# checks it at each start (client/desktop/src/program.ts): tried here on
# what was really packed, as no test's own `banda` is, so an app whose
# window cannot start is not released. The copy carries what the engine's
# bundle carries, so an engine the window started lacks nothing that one
# that updated itself has. Windows' paths as Node reads them.
packed=$(cd "$resources" && { pwd -W 2>/dev/null || pwd; })
BANDA_PACKED=$packed BANDA_PACKED_BUNDLE=$bundle \
  pnpm --filter @banda/desktop exec vitest run src/packed.test.ts
