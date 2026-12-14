// Fails once a fallback for an older Stable has outlived it (#3387):
//
//   node scripts/fallbacks.mjs
//
// A Banda understands the last Stable, and no older one. Where code reads
// what that Stable says in a form a newer Banda no longer says, as words
// in place of a refusal's field, it marks the place with a comment:
//
//   // fallback: Stable 0.3159.0
//
// Once the Stable, the release GitHub marks Latest, is above a marked
// version, no Banda it must understand says that form, and the fallback
// goes: this fails, naming each, until it has. It calls GitHub with
// GH_TOKEN, or the token `gh` holds.
import { execFileSync } from "node:child_process"
import { resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { above } from "../sdk/contract/src/version.ts"
import { REPO, githubWith, tokenOf, versionOf } from "./releases.mjs"

const MARK = /fallback: Stable (\d+\.\d+\.\d+)/

/** Each marked line `git grep` printed in `listing`, as `file:line:text`,
 * with the version it is for. */
export function markedIn(listing) {
  return listing
    .split("\n")
    .map((line) => ({
      at: line.split(":", 2).join(":"),
      version: line.match(MARK)?.[1],
    }))
    .filter((one) => one.version)
}

/** Those of `marked` the Stable at `stable` outlived. */
export const outlived = (marked, stable) =>
  marked.filter(({ version }) => above(stable, version))

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = resolve(fileURLToPath(import.meta.url), "../..")
  let listing = ""
  try {
    listing = execFileSync(
      "git",
      ["grep", "-n", "fallback: Stable", "--", ".", ":!scripts/fallbacks*"],
      { cwd: root, encoding: "utf8" }
    )
  } catch (error) {
    // git grep says nothing found by its status 1.
    if (error.status !== 1) throw error
  }
  const marked = markedIn(listing)
  const github = githubWith(tokenOf())
  const stable = versionOf(
    await github("GET", `/repos/${REPO}/releases/latest`)
  )
  if (!stable) throw new Error("the Latest release names no version")
  const old = outlived(marked, stable)
  for (const { at, version } of old)
    console.error(
      `${at}: a fallback for Stable ${version}, and the Stable is ${stable}: remove it`
    )
  console.log(
    `${marked.length} fallbacks, ${old.length} outlived by Stable ${stable}`
  )
  if (old.length) process.exit(1)
}
