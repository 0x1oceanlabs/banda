// The version of a release built from a commit of main (ADR 0092, decision
// 5), for the release workflow's one job that counts:
//
//   node scripts/version.mjs <commit>
//
// The version is MAJOR.N.0, with `.github/release.toml`'s numbers as the
// commit holds them: N counts main's first-parent line up to the commit
// (sdk/contract/src/version.ts). It says `version=` and `build=true` to
// the workflow. The build refuses, and this ends red: a commit not on
// main, an N below 1 or above 65,000, and a version below the line, which
// is the higher of the newest release and the `banda-dev` cask (decision
// 10), as nothing goes back a version. A commit whose release is out
// builds nothing more: it says `build=false` and ends green. A release
// that went out without its Mac's or Windows' files gets them from that
// run's failed jobs run again, not from another run of the commit.
//
// It reads `origin/main` of the repository git finds: the workflow's
// clone of main's history without trees or tags, which GIT_DIR names. GITHUB_REPOSITORY comes from the workflow, and
// GITHUB_TOKEN, which only reads.
import { execFileSync } from "node:child_process"
import { appendFileSync, readFileSync } from "node:fs"

import { inTheWay, numbersIn, versionAt } from "../sdk/contract/src/version.ts"

/** Where the tap keeps Banda Dev's cask (scripts/cask.mjs). */
const CASK =
  "https://raw.githubusercontent.com/0x1oceanlabs/homebrew-banda/HEAD/Casks/banda-dev.rb"

const [commit] = process.argv.slice(2)
const repo = process.env.GITHUB_REPOSITORY
const token = process.env.GITHUB_TOKEN
if (!commit || !repo) {
  throw new Error("GITHUB_REPOSITORY=<owner/name> version.mjs <commit>")
}

const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim()
const say = (line) => {
  console.log(line)
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(process.env.GITHUB_OUTPUT, `${line}\n`)
  }
}
/** Ends red, with why as the run's page shows it. */
function refuse(why) {
  console.log(`::error::${why}`)
  process.exit(1)
}

// "On main" is on its first-parent line, where a commit inside a merge
// is not, and has no N: main's commit at this one's count is this one.
const counted = (...args) =>
  Number(git("rev-list", "--count", "--first-parent", ...args))
let count
let there
try {
  count = counted(commit)
  there = git(
    "rev-list",
    "--first-parent",
    `--skip=${Math.max(counted("origin/main") - count, 0)}`,
    "--max-count=1",
    "origin/main"
  )
} catch {
  // A commit main's history has not.
}
if (!there || there !== git("rev-parse", `${commit}^{commit}`)) {
  refuse(`${commit} is not on main's first-parent line: it has no number.`)
}

let version
try {
  version = versionAt(
    count,
    numbersIn(readFileSync(".github/release.toml", "utf8"))
  )
} catch (error) {
  refuse(error.message)
}

// The line: every published release, and the cask, which keeps a
// withdrawn release's version.
const releases = await fetch(
  `https://api.github.com/repos/${repo}/releases?per_page=100`,
  {
    headers: {
      accept: "application/vnd.github+json",
      "x-github-api-version": "2022-11-28",
      ...(token && { authorization: `Bearer ${token}` }),
    },
  }
)
if (!releases.ok) {
  throw new Error(`the releases of ${repo}: ${releases.status}`)
}
const out = (await releases.json())
  .filter((release) => !release.draft && release.tag_name.startsWith("v"))
  .map((release) => release.tag_name.slice(1))
const tap = await fetch(CASK)
if (!tap.ok && tap.status !== 404) {
  throw new Error(`the tap's cask: ${tap.status}`)
}
const cask = tap.ok
  ? /^\s*version "(.+)"$/m.exec(await tap.text())?.[1]
  : undefined

if (out.includes(version)) {
  console.log(
    `::notice::${version} is out already, from this commit: nothing more is built.`
  )
  say("build=false")
  process.exit(0)
}
const over = inTheWay(version, [...out, ...(cask ? [cask] : [])])
if (over) {
  refuse(
    `${version} is not above ${over}, which is out: nothing goes back a version.`
  )
}

say(`version=${version}`)
say("build=true")
