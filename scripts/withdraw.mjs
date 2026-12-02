// Withdraws a bad release, a Stable or a Dev, on Roma's word (ADR 0092,
// decision 10; ADR 0141, decision 3):
//
//   node scripts/withdraw.mjs [--dry-run] [--yes] <number> "<why>"
//
// <number> is the release's as a Person reads it, `1780`, or its version,
// `0.1780.0`. It lists that release and every one above it, which hold
// the same code, and on Roma's yes deletes them and keeps their tags.
// Nothing goes back a version: a Banda that took one keeps it, and the
// fix comes forward, through main and a promotion.
//
// - Latest falls back to the Stable before, which it marks so and checks;
//   with none before, no release is Latest, and Banda finds no Stable.
// - The casks are left as they are: a cask keeps a withdrawn release's
//   version, so `brew install` fails for a new install until the next
//   release, and no Mac goes back.
// - It opens the hold, an issue labelled `hold-stable` and `hold-dev`
//   that says why. Nothing reads a hold yet, and no publish refuses a
//   tag that has no release: both come with ADR 0092's step 5a. Until
//   then the next merge to main is published as a Dev all the same, and
//   a release run of a withdrawn commit must not be run again.
//
// A release that is no longer out, as one of the Devs release.mjs
// removed, still names where the bad code began: those above it go. A
// run that stopped midway is run again and finishes: what is left to
// delete, Latest, and the hold if none is open.
//
// With `--dry-run` it reads, lists and changes nothing; `--yes` is the
// yes, given beforehand. `--repo` names a scratch repository, to try it.
// It calls GitHub with GH_TOKEN, or the token `gh` holds.
import { createInterface } from "node:readline/promises"

import { above } from "../sdk/contract/src/version.ts"
import {
  REPO,
  everyRelease,
  githubWith,
  orNone,
  outIn,
  stablesIn,
  told,
  tokenOf,
  versionMeant,
  versionOf,
} from "./releases.mjs"

const USAGE = 'withdraw.mjs [--dry-run] [--yes] <number> "<why>"'

/** Ends 1, with why. */
function refuse(why) {
  console.error(`withdraw.mjs: ${why}`)
  process.exit(1)
}

let said
try {
  said = told(process.argv.slice(2), {
    "dry-run": { type: "boolean" },
    yes: { type: "boolean" },
    repo: { type: "string" },
  })
} catch (error) {
  refuse(`${error.message}\n${USAGE}`)
}
const repo = said.repo ?? REPO
const [number, why, ...more] = said.words
const version = number === undefined ? undefined : versionMeant(number)
if (!version || !why?.trim() || more.length > 0) {
  refuse(
    `${USAGE}: a release's number, as 1780 or 0.1780.0, and why it is withdrawn, in quotes`
  )
}

const github = githubWith(tokenOf())
const releases = await everyRelease(github, repo)
const tag = `v${version}`
// That release and every one above it, highest first.
const going = outIn(releases).filter(
  (release) => !above(version, versionOf(release))
)
// With nothing left to delete, a tag kept says an earlier run deleted its
// release, and this one finishes it; with no tag, no release was there.
if (
  going.length === 0 &&
  !(await orNone(github("GET", `/repos/${repo}/git/ref/tags/${tag}`)))
) {
  refuse(`${tag} is not out, nor any release above it: nothing to withdraw.`)
}
// The Stable that is left, which Latest must be.
const left = stablesIn(releases).find((stable) => !going.includes(stable))
const title = `Withdrawn: ${tag} and what is above it`

console.log(
  going.length === 0
    ? `No release at or above ${tag} is out any more: this finishes its withdrawal.`
    : `Withdrawing ${tag} deletes ${going.length === 1 ? "this release" : `these ${going.length} releases`} of ${repo} and keeps ${going.length === 1 ? "its tag" : "their tags"}:`
)
for (const release of going) {
  console.log(
    `  ${release.tag_name}  ${release.name}${release.prerelease ? "" : "  (a Stable)"}`
  )
}
console.log(
  left
    ? `Latest is to be ${left.name}, at ${left.tag_name}.`
    : "No Stable is left: no release is to be Latest, and Banda finds none until the next promotion."
)
if (said["dry-run"]) {
  console.log("A dry run: nothing was changed.")
  process.exit(0)
}
if (going.length > 0 && !said.yes) {
  const asks = createInterface({ input: process.stdin, output: process.stdout })
  const answer = await asks.question("Delete them? Type yes: ")
  asks.close()
  if (answer.trim() !== "yes") refuse("nothing was deleted.")
}

for (const release of going) {
  await github("DELETE", `/repos/${repo}/releases/${release.id}`)
  console.log(`${release.tag_name}: deleted, its tag kept`)
}

// Latest, read as it is now: put on the Stable that is left, where it is
// not there, and read again.
const latestNow = () => orNone(github("GET", `/repos/${repo}/releases/latest`))
if (left && (await latestNow())?.tag_name !== left.tag_name) {
  await github("PATCH", `/repos/${repo}/releases/${left.id}`, {
    make_latest: "true",
  })
}
const latest = await latestNow()
if (latest?.tag_name !== left?.tag_name) {
  throw new Error(
    `GitHub marks ${latest?.tag_name ?? "no release"} Latest, not ${left?.tag_name ?? "none"}: Banda would find the wrong Stable. Run it again.`
  )
}
console.log(left ? `Latest is ${left.name}.` : "No release is Latest.")

// The hold, once: a run again finds the one an earlier run opened.
const open = await github(
  "GET",
  `/repos/${repo}/issues?labels=hold-dev&state=open&per_page=100`
)
const hold =
  open.find((issue) => issue.title === title) ??
  (await github("POST", `/repos/${repo}/issues`, {
    title,
    body: [
      why.trim(),
      "",
      `Withdrawn with \`scripts/withdraw.mjs\`, which deleted these releases and kept their tags:`,
      "",
      ...going.map((release) => `- \`${release.tag_name}\` ${release.name}`),
      "",
      "This is the hold (ADR 0092, decisions 9 and 10): the fix on main ends it. No publish reads a hold yet, so the next merge to main is published as a Dev all the same.",
    ].join("\n"),
    labels: ["hold-stable", "hold-dev"],
  }))
console.log(`The hold: ${hold.html_url}`)
console.log(
  "No publish reads a hold yet: the next merge to main is published as a Dev all the same. The fix goes through main, then promote.mjs."
)
