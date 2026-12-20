import assert from "node:assert/strict"
import { test } from "node:test"
import { caskOf, notarizedIn } from "./cask.mjs"

const cask = (notarized) =>
  caskOf({
    which: "dev",
    version: "0.5.0",
    zip: "/tmp/banda-dev-0.5.0-arm64-mac.zip",
    sha256: "0".repeat(64),
    notarized,
  })

test("a notarized app is known by the ticket stapler put in it", () => {
  const signed = ["banda-dev.app/Contents/_CodeSignature/CodeResources"]
  assert.equal(notarizedIn(signed, "banda-dev.app"), false)
  const notarized = [...signed, "banda-dev.app/Contents/CodeResources"]
  assert.equal(notarizedIn(notarized, "banda-dev.app"), true)
  assert.equal(notarizedIn(notarized, "banda.app"), false)
})

test("a notarized app's cask leaves updates to it and keeps its quarantine (ADR 0205)", () => {
  assert.match(cask(true), /^ {2}auto_updates true$/m)
  assert.doesNotMatch(cask(true), /quarantine"/)
})

test("an app signed ad hoc has its quarantine taken off, and brew upgrades it (ADR 0121)", () => {
  assert.doesNotMatch(cask(false), /auto_updates/)
  assert.match(
    cask(false),
    /"com\.apple\.quarantine", "\{\{appdir\}\}\/Banda Dev\.app"/
  )
  assert.match(
    cask(false),
    /url ".*\/v#\{version\}\/banda-dev-#\{version\}-arm64-mac\.zip"/
  )
})
