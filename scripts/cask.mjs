// Writes the Homebrew cask of a Mac release (ADR 0033, decision 6), for
// the release workflow to put in the tap 0x1oceanlabs/homebrew-banda:
//
//   node scripts/cask.mjs <stable|dev> <version> <zip> > Casks/<name>.rb
//
// The cask is written whole each time, so the tap holds no other copy of
// it to keep in step: its version, the zip's sha256 and whether its app is
// notarized are all that change from one release to the next.
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { readFileSync } from "node:fs"
import { basename } from "node:path"

import { CHANNELS, DESCRIPTION } from "../client/desktop/src/channel.ts"

/** Whether the zip whose files are `entries` holds `bundle` notarized:
 * stapler puts Apple's ticket in the app as `Contents/CodeResources`,
 * which an app signed ad hoc has not (its own is in `_CodeSignature/`). */
export const notarizedIn = (entries, bundle) =>
  entries.includes(`${bundle}/Contents/CodeResources`)

/**
 * The cask of `which`'s app at `version`, from its zip's name and
 * sha256. A notarized app updates itself, so brew leaves its upgrades to
 * it, and Gatekeeper lets it open as it is (ADR 0205, decision 3); one
 * signed ad hoc has its quarantine taken off (ADR 0033, decision 6).
 */
export function caskOf({ which, version, zip, sha256, notarized }) {
  const channel = CHANNELS[which]
  // The zip as electron-builder names it (artifactName), with the version
  // left to the cask, so `brew` reads one version.
  const file = basename(zip).replace(version, "#{version}")
  // electron-builder names the bundle in the zip by the executable
  // (`banda-dev.app`); it goes into Applications by the app's name.
  const bundle = `${channel.folder}.app`
  const app = `${channel.name}.app`
  // brew's audit wants no article first.
  const desc = DESCRIPTION.replace(/^an? (.)/i, (_, first) =>
    first.toUpperCase()
  )
  const support = `~/Library/Application Support`
  const opens = notarized
    ? `  # Notarized, and it updates itself (ADR 0205): brew only installs it.
  auto_updates true
`
    : `  # Signed ad hoc, not notarized: without its quarantine Gatekeeper lets it
  # open. Homebrew's own steps, as its Ruby postflight is deprecated.
  postflight_steps do
    run "/usr/bin/xattr",
        args: ["-dr", "com.apple.quarantine", "{{appdir}}/${app}"]
  end
`

  return `# Written by the release workflow of 0x1oceanlabs/banda
# (scripts/cask.mjs): a change here is lost at the next release.
cask "${channel.folder}" do
  version "${version}"
  sha256 "${sha256}"

  url "https://github.com/0x1oceanlabs/banda/releases/download/v#{version}/${file}"
  name "${channel.name}"
  desc "${desc}"
  homepage "https://banda.so"

  depends_on arch: :arm64

  app "${bundle}", target: "${app}"

${opens}
  # The engine's launchd job (ADR 0086, decision 1): only zap takes it
  # away, so an upgrade, whose uninstall runs, leaves the engine and its
  # Agents running (decision 6).
  zap launchctl: "${channel.appId}.engine",
      trash:     [
        "~/Library/LaunchAgents/${channel.appId}.engine.plist",
        "${support}/${channel.folder}",
        "${support}/${channel.name}",
        "~/Library/Caches/${channel.appId}",
        "~/Library/Caches/${channel.appId}.ShipIt",
        "~/Library/Preferences/${channel.appId}.plist",
        "~/Library/Saved Application State/${channel.appId}.savedState",
      ]
end
`
}

if (process.argv[1] === import.meta.filename) {
  const [which, version, zip] = process.argv.slice(2)
  if (!["stable", "dev"].includes(which) || !version || !zip) {
    throw new Error("cask.mjs <stable|dev> <version> <zip>")
  }
  const sha256 = createHash("sha256").update(readFileSync(zip)).digest("hex")
  const entries = execFileSync("unzip", ["-Z1", zip], {
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  }).split("\n")
  const notarized = notarizedIn(entries, `${CHANNELS[which].folder}.app`)
  process.stdout.write(caskOf({ which, version, zip, sha256, notarized }))
}
