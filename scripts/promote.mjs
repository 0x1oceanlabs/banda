// Promotes a Dev to Banda, the Stable, each morning by scripts/due.mjs or
// on Roma's word (ADR 0194; ADR 0141, decision 2; ADR 0092, decisions 4,
// 7 and 10):
//
//   node scripts/promote.mjs [--dry-run] [--cask-to <file>] <number>
//
// <number> is the Dev's as a Person reads it, `1780`, or its version,
// `0.1780.0`. With none it refuses, and lists the Devs that could be
// promoted. It builds nothing and moves no tag: the release already holds
// Banda's files, packed beside Banda Dev's from the one commit. It
//
// - refuses a Dev that is not out, one below the Stable that is out or
//   the `banda` cask, as nothing goes back a version, one built before
//   Banda told a Stable by its tag (`FIRST_STABLE`), one whose set of
//   Banda's files is not whole (`lacks`), or whose Mac zip is not the one
//   its update file names, and one with a file that no attestation of
//   its update files by release.yml on main names (`unattested`);
// - titles the release as a Person reads it, `Banda 1780 · 2 Dec`, takes
//   its prerelease mark off and marks it Latest, which is how Banda finds
//   it (`feed::Which::takes`), and writes into its notes the PRs main
//   took since the Stable before;
// - writes the `banda` cask into the tap from the release's zip, or with
//   `--cask-to` into that file, for a run whose token cannot write the
//   tap, which pushes it with the tap's key (`ci/tap.sh`, due.yml);
// - says what `tests (Windows)` and `macos`, no merge gate, said at the
//   Dev's commit (`saidAt`), and refuses nothing for it: whether a red
//   one holds is Roma's word (#2663);
// - refuses a Dev whose `two-way` run, the last Stable against it both
//   ways (ci/two-way.sh), is not green at its commit (ADR 0183, decision 8).
//
// The release stays a Dev: its tag, its files and Banda Dev's update
// files are as they were, and Banda Dev takes every release. Promoting
// the Stable that is out again finishes what a run left undone. With
// `--dry-run` it reads and checks all of that, the zip too, says what it
// would do, and changes nothing. `--repo` and `--tap`, both, name a
// scratch repository's, to try it. It calls GitHub with GH_TOKEN, or the
// token `gh` holds.
import { execFile, execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { basename, join, resolve } from "node:path"
import { promisify } from "node:util"

import {
  above,
  dayIn,
  notesSince,
  numberOf,
  saidOf,
} from "../sdk/contract/src/version.ts"
import {
  FIRST_STABLE,
  REPO,
  STABLE_FEEDS,
  TAP,
  bytesOf,
  caskIn,
  everyRelease,
  feedIn,
  fileOf,
  githubWith,
  lacks,
  orNone,
  outIn,
  prsBetween,
  saidAt,
  stablesIn,
  told,
  tokenOf,
  unattested,
  versionMeant,
  versionOf,
} from "./releases.mjs"
import { handList } from "./untried.mjs"

/** Ends 1, with why. */
function refuse(why) {
  console.error(`promote.mjs: ${why}`)
  process.exit(1)
}

const USAGE = "promote.mjs [--dry-run] [--cask-to <file>] <number>"
/** The run of the last Stable against a Dev, both ways (ci/two-way.sh). */
const TWO_WAY = "two-way.yml"
let said
try {
  said = told(process.argv.slice(2), {
    "dry-run": { type: "boolean" },
    "cask-to": { type: "string" },
    repo: { type: "string" },
    tap: { type: "string" },
  })
} catch (error) {
  refuse(`${error.message}\n${USAGE}`)
}
const { words } = said
const dry = said["dry-run"] === true
// A trial names both, so a scratch repository's Stable never writes
// Banda's cask.
if ((said.repo === undefined) !== (said.tap === undefined)) {
  refuse("--repo and --tap go together: a trial's Stable has a tap of its own")
}
const repo = said.repo ?? REPO
const tap = said.tap ?? TAP
const version = words[0] === undefined ? undefined : versionMeant(words[0])
if (words.length > 1 || (words.length === 1 && !version)) {
  refuse(
    `"${words.join(" ")}" is no Dev's number: ${USAGE}, as 1780 or 0.1780.0`
  )
}

const token = tokenOf()
const github = githubWith(token)
const CASK = "Casks/banda.rb"

/** The line a Stable must not be below (ADR 0092, decision 10): the
 * Stable that is out, which is the release marked Latest, and the `banda`
 * cask, which keeps a withdrawn Stable's version; with the cask's text
 * and its `sha` in the tap, when there is one. */
async function lineNow() {
  const [latest, kept] = await Promise.all([
    orNone(github("GET", `/repos/${repo}/releases/latest`)),
    caskIn(github, tap),
  ])
  return {
    stable: latest && versionOf(latest),
    cask: kept?.version,
    text: kept?.text,
    sha: kept?.sha,
  }
}
/** What of `line` is above `version`, which is then below the line. */
const over = (line, version) =>
  [line.stable, line.cask].find((at) => at && above(at, version))

/** Each of Banda's update files `release` holds, its text by its name. */
async function feedsOf(release) {
  const feeds = {}
  await Promise.all(
    STABLE_FEEDS.map(async (name) => {
      const asset = fileOf(release, name)
      if (asset) feeds[name] = String(await bytesOf(token, repo, asset))
    })
  )
  return feeds
}

/** The files that `file`'s attestations by release.yml on main name: none
 * where GitHub holds no attestation of it. gh is asked once more where it
 * fails otherwise, and then its word stops the promotion: a GitHub that
 * does not answer is not a file nobody attested. */
async function namedBeside(file, again = true) {
  try {
    const { stdout } = await promisify(execFile)(
      "gh",
      [
        ...["attestation", "verify", file, "--repo", repo],
        "--cert-identity",
        `https://github.com/${repo}/.github/workflows/release.yml@refs/heads/main`,
        ...["--deny-self-hosted-runners", "--format", "json"],
      ],
      { env: { ...process.env, GH_TOKEN: token }, maxBuffer: 2 ** 26 }
    )
    return JSON.parse(stdout).flatMap(
      (one) => one.verificationResult.statement.subject
    )
  } catch (error) {
    const why = (error.stderr || error.message).trim()
    if (why.includes("HTTP 404")) return []
    if (!again) {
      throw new Error(
        `gh could not verify the attestation of ${basename(file)}: ${why}`
      )
    }
    await new Promise((done) => setTimeout(done, 10_000))
    return namedBeside(file, false)
  }
}

/** Each update file of `release`, both apps', its text and the files its
 * attestations name. One names every file its job published, so no large
 * file is read. */
async function attestedIn(release) {
  const dir = mkdtempSync(join(tmpdir(), "banda-attested-"))
  try {
    return await Promise.all(
      release.assets
        .filter(({ name }) => name.endsWith(".yml"))
        .map(async (asset) => {
          const text = String(await bytesOf(token, repo, asset))
          const file = join(dir, asset.name)
          writeFileSync(file, text)
          return { text, files: await namedBeside(file) }
        })
    )
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

// The tap must be there: with none, its cask would read as not written yet.
if (!(await orNone(github("GET", `/repos/${tap}`)))) {
  refuse(`the tap ${tap} is not there, or this token does not see it.`)
}
const releases = await everyRelease(github, repo)
const line = await lineNow()
/** Whether a Banda built at `at` finds a Stable (`FIRST_STABLE`). */
const finds = (at) => !above(FIRST_STABLE, at)

if (!version) {
  // Those that hold every update file of Banda's; the rest of what a
  // promotion checks is read once one is named.
  const could = outIn(releases).filter((release) => {
    const at = versionOf(release)
    return (
      at !== line.stable &&
      !over(line, at) &&
      finds(at) &&
      STABLE_FEEDS.every((name) => fileOf(release, name))
    )
  })
  console.error(
    [
      "promote.mjs: which Dev? promote.mjs [--dry-run] <number>",
      line.stable
        ? `Banda is ${numberOf(line.stable)}.`
        : "No Stable is out yet.",
      could.length > 0
        ? "These hold Banda's files and could be promoted:"
        : "No Dev that could be promoted holds Banda's files.",
      ...could.map(
        (release) => `  ${numberOf(versionOf(release))}  ${release.name}`
      ),
    ].join("\n")
  )
  process.exit(1)
}

const tag = `v${version}`
const release = releases.find((one) => versionOf(one) === version)
if (!release) {
  refuse(
    `${tag} is not out: no release is published at it. It was withdrawn, or never published.`
  )
}
const under = over(line, version)
if (under) {
  refuse(
    `${version} is below ${under}, ${under === line.stable ? "the Stable that is out" : "which the banda cask is at"}: nothing goes back a version.`
  )
}
if (!finds(version)) {
  refuse(
    `${version} is below ${FIRST_STABLE}, the first whose Banda tells a Stable by its tag: installed from it, Banda would never update.`
  )
}
const feeds = await feedsOf(release)
const lacking = lacks(release, version, feeds)
if (lacking.length > 0) {
  refuse(
    `${tag} does not hold all of Banda's files, so it is not promoted:\n${lacking.map((one) => `  ${one}`).join("\n")}`
  )
}
// A trial's files, in a scratch repository, no build of main made.
const unknown =
  repo === REPO
    ? unattested(
        release,
        version,
        await attestedIn(release).catch((error) => refuse(error.message))
      )
    : []
if (unknown.length > 0) {
  refuse(
    `${tag} holds files that no attestation of its update files by release.yml on main names, so it is not promoted:\n${unknown.map((one) => `  ${one}`).join("\n")}`
  )
}

// What it becomes.
const name = saidOf("Banda", version, dayIn(release.body ?? ""))
const before = stablesIn(releases).find((stable) =>
  above(version, versionOf(stable))
)
// The first Stable has none before it: its notes stay the Dev's.
const prs = before
  ? await prsBetween(github, repo, before.tag_name, tag)
  : undefined
const body = prs ? notesSince(release.body ?? "", prs) : release.body

// The cask, written by scripts/cask.mjs from the zip as the release has
// it, which must be the one the Mac's update file names.
const zip = feedIn(feeds["latest-mac.yml"]).files[0]
const bytes = await bytesOf(token, repo, fileOf(release, zip.url))
const sha512 = createHash("sha512").update(bytes).digest("base64")
if (sha512 !== zip.sha512) {
  refuse(
    `${zip.url} is not the file latest-mac.yml names: its sha512 is ${sha512}, not ${zip.sha512}.`
  )
}
const work = mkdtempSync(join(tmpdir(), "banda-promote-"))
let cask
try {
  const file = join(work, zip.url)
  writeFileSync(file, bytes)
  cask = execFileSync(
    process.execPath,
    [resolve(import.meta.dirname, "cask.mjs"), "stable", version, file],
    { encoding: "utf8" }
  )
} finally {
  rmSync(work, { recursive: true, force: true })
}

console.log(`${name}, of ${release.name} at ${tag}: ${release.html_url}`)
console.log(
  `  files: whole, ${STABLE_FEEDS.length} update files and each file they name; ${zip.url} is the one latest-mac.yml names`
)
console.log(
  repo === REPO
    ? `  attested: all ${release.assets.length} files, by release.yml on main`
    : "  attested: not asked, in a scratch repository"
)
console.log(`  title: ${release.name} → ${name}`)
console.log(
  `  marks: ${release.prerelease ? "its prerelease mark goes" : "no prerelease already"}; Latest, which ${line.stable ? `${line.stable === version ? "it is" : `${line.stable} was`}` : "no release was"}`
)
console.log(
  before
    ? `  notes: the PRs since ${before.name}: ${prs.map((pr) => `#${pr.number}`).join(", ") || "none"}`
    : "  notes: as they are, the first Stable's"
)
console.log(
  `  cask: ${CASK} in ${tap} at ${version}${line.cask ? `; it is at ${line.cask}` : "; there is none yet"}`
)
// No merge gate, yet a Stable is promoted knowing what they said.
const { sha, commit } = await github("GET", `/repos/${repo}/commits/${tag}`)
const at = { sha, date: commit.committer.date }
// The last Stable against this Dev, both ways (ADR 0183, decision 8), is
// the one whose red refuses, as a Banda must understand the Stable before.
const runs = ["windows.yml", "macos.yml", TWO_WAY]
const saids = await Promise.all(
  runs.map((workflow) => saidAt(github, repo, at, workflow))
)
runs.forEach((workflow, i) => console.log(`  ${workflow}: ${saids[i].said}`))
const twoWay = saids[runs.indexOf(TWO_WAY)]
if (twoWay.conclusion !== "success")
  refuse(
    `${tag} is not promoted: ${TWO_WAY}, the last Stable against it both ways, is not green at it (${twoWay.said}).`
  )
// What the PRs it takes left untried, for a hand to try (#3455).
if (prs) console.log(`\n${handList(`${name} takes`, prs)}\n`)
if (dry) {
  console.log("A dry run: nothing was changed.")
  process.exit(0)
}

// The line, read again just before it is crossed (ADR 0092, decision 10).
const now = await lineNow()
const crossed = over(now, version)
if (crossed) refuse(`${version} is below ${crossed}, which is out now.`)

await github("PATCH", `/repos/${repo}/releases/${release.id}`, {
  name,
  body,
  prerelease: false,
  make_latest: "true",
})
const latest = await github("GET", `/repos/${repo}/releases/latest`)
if (latest.tag_name !== tag) {
  throw new Error(
    `${tag} was promoted, yet GitHub marks ${latest.tag_name} Latest: Banda does not find it. Run it again.`
  )
}
console.log(`${name} is out, and Latest: ${latest.html_url}`)

if (said["cask-to"] !== undefined) {
  writeFileSync(said["cask-to"], cask)
  console.log(`${CASK} for ${tap} is in ${said["cask-to"]}, at ${version}.`)
} else if (now.text === cask) {
  console.log(`${CASK} in ${tap} is at ${version} already.`)
} else {
  await github("PUT", `/repos/${tap}/contents/${CASK}`, {
    message: `banda ${version}`,
    content: Buffer.from(cask).toString("base64"),
    ...(now.sha && { sha: now.sha }),
  })
  console.log(`${CASK} in ${tap} is at ${version}.`)
}
