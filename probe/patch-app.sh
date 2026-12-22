#!/usr/bin/env bash
# The older Stable with this fix put into its window: patch-app.sh <AppImage> <folder>
# makes <folder>/squashfs-root, whose app.asar has Releases.setRequestHeaders (#5224).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); mkdir -p "$2"; cd "$2"; "$1" --appimage-extract > /dev/null
R=$PWD/squashfs-root/resources; export npm_config_cache=$PWD/npm; A="npx --yes @electron/asar@4.0.1"
$A extract "$R/app.asar" app
node - app <<'N'
const fs = require("fs"), path = require("path")
let done = 0
const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).forEach((e) => {
  const p = path.join(d, e.name)
  if (e.isDirectory()) return e.name === "node_modules" ? 0 : walk(p)
  if (!/^main\.[cm]?js$/.test(e.name)) return
  const s = fs.readFileSync(p, "utf8"), at = s.search(/\bReleases\d* = class extends/)
  if (at < 0) return
  const i = s.indexOf("async getLatestVersion() {", at)
  fs.writeFileSync(p, s.slice(0, i) + `setRequestHeaders(headers) {
    const kept = { ...headers }
    delete kept["x-user-staging-id"]
    super.setRequestHeaders(kept)
  }
  ` + s.slice(i)); done++; console.log("patched", p, at, i)
})
walk(process.argv[2]); if (done !== 1) { console.error("patched", done); process.exit(1) }
N
ls "$R" | grep unpacked || true
$A pack app "$R/app.asar" --unpack "{*.node,*.so,*.so.*}"; ls -la "$R/app.asar"
