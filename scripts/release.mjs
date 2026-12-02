// Publishes what scripts/package.sh packed as a GitHub release (ADR 0033,
// step 3), for the release workflow:
//
//   node scripts/release.mjs dev <version> <commit> <files…>
//   node scripts/release.mjs add <version> <files…>
//
// A Dev is a prerelease v<version> made at <commit>, its version counted
// from main (scripts/version.mjs) and its title what a Person reads, as
// `Banda Dev 1763 · 1 Dec`; its notes say the commit's day and a line for
// each PR main took since the Dev before it, which Banda reads to say what
// an update holds (ADR 0092, step 4). Only the last 20 Dev releases are
// kept.
// `add` puts the Mac's or Windows' files on a release already out (ADR
// 0033, decision 6; ADR 0090, step 6), and Banda's, packed beside the
// Dev's (ADR 0092, step 5b), and says `added=true` to the workflow.
// GITHUB_TOKEN and GITHUB_REPOSITORY come from the workflow.
//
// It publishes no Stable: a Stable is no longer the release of a tag
// pushed by hand, and Banda will be promoted from a Dev on Roma's word
// (ADR 0092, step 2; ADR 0141, decision 2).
import { execFileSync } from "node:child_process"
import { appendFileSync, readFileSync, statSync } from "node:fs"
import { basename } from "node:path"

import {
  above,
  inTheWay,
  notesOf,
  saidOf,
} from "../sdk/contract/src/version.ts"

const KEEP_DEV = 20
const [channel, version, ...files] = process.argv.slice(2)
const adding = channel === "add"
const commit = adding ? "" : files.shift()
if (
  !["dev", "add"].includes(channel) ||
  !version ||
  !(adding || commit) ||
  !files.length
) {
  throw new Error(
    "release.mjs dev <version> <commit> <files…>, or add <version> <files…>"
  )
}
const repo = process.env.GITHUB_REPOSITORY
const token = process.env.GITHUB_TOKEN
if (!repo || !token) throw new Error("GITHUB_REPOSITORY and GITHUB_TOKEN")

async function github(method, path, body, base = "https://api.github.com") {
  const response = await fetch(`${base}${path}`, {
    method,
    headers: {
      authorization: `Bearer ${token}`,
      accept: "application/vnd.github+json",
      "x-github-api-version": "2022-11-28",
      ...(body instanceof Buffer
        ? { "content-type": "application/octet-stream" }
        : body && { "content-type": "application/json" }),
    },
    body:
      body instanceof Buffer || body === undefined
        ? body
        : JSON.stringify(body),
  })
  if (!response.ok) {
    const text = await response.text()
    throw Object.assign(
      new Error(`${method} ${path}: ${response.status} ${text}`),
      {
        status: response.status,
      }
    )
  }
  return response.status === 204 ? undefined : response.json()
}

const tag = `v${version}`
const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim()
const releases = await github("GET", `/repos/${repo}/releases?per_page=100`)

async function upload(release, file) {
  const name = basename(file)
  console.log(
    `${tag}: ${name}, ${(statSync(file).size / 2 ** 20).toFixed(0)} MB`
  )
  await github(
    "POST",
    `/repos/${repo}/releases/${release.id}/assets?name=${encodeURIComponent(name)}`,
    readFileSync(file),
    "https://uploads.github.com"
  )
}

if (adding) {
  // A Dev the fallback below skipped has no release to add to.
  const release = releases.find((r) => r.tag_name === tag && !r.draft)
  if (!release) {
    console.log(`::warning::${tag} is not out: these files are not added.`)
    process.exit(0)
  }
  // A run again replaces what it added before.
  for (const file of files) {
    const same = release.assets.find((a) => a.name === basename(file))
    if (same)
      await github("DELETE", `/repos/${repo}/releases/assets/${same.id}`)
    await upload(release, file)
  }
  console.log(release.html_url)
  // For the next step, which puts the cask in the tap.
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(process.env.GITHUB_OUTPUT, "added=true\n")
  }
  process.exit(0)
}

// A run again, or another build of the commit (the same version, so the
// same tag): a release it left as a draft goes; one it published is done.
for (const r of releases.filter((r) => r.tag_name === tag)) {
  if (!r.draft) {
    console.log(`${tag}: already published, ${r.html_url}`)
    process.exit(0)
  }
  await github("DELETE", `/repos/${repo}/releases/${r.id}`)
}

const subject = git("log", "-1", "--format=%s", commit)
// The commit's day, in UTC, as the build bakes it in (scripts/package.sh).
const date = execFileSync(
  "git",
  ["log", "-1", "--date=format-local:%Y-%m-%d", "--format=%cd", commit],
  { encoding: "utf8", env: { ...process.env, TZ: "UTC0" } }
).trim()

// The PRs main took since the Dev before this one, as GitHub knows them:
// the commits between the two, and the PRs that brought each. No git is
// asked, so a shallow checkout does. A release goes out without them
// rather than not at all.
async function prsSince() {
  const before = releases
    .filter((r) => !r.draft && r.tag_name.startsWith("v"))
    .map((r) => r.tag_name.slice(1))
    .filter((other) => above(version, other))
    .reduce((top, other) => (top && above(top, other) ? top : other), "")
  if (!before) return []
  const { commits } = await github(
    "GET",
    `/repos/${repo}/compare/v${before}...${commit}`
  )
  const found = await Promise.all(
    commits.map(({ sha }) =>
      github("GET", `/repos/${repo}/commits/${sha}/pulls`)
    )
  )
  const prs = new Map(
    found
      .flat()
      .filter((pr) => pr.merged_at)
      .map((pr) => [pr.number, pr.title])
  )
  return [...prs]
    .map(([number, title]) => ({ number, title }))
    .sort((a, b) => a.number - b.number)
}
const prs = await prsSince().catch((error) => {
  console.log(`::warning::${tag} names no PRs in its notes: ${error.message}`)
  return []
})

// A draft first, so nobody (electron-updater, step 5) sees a release
// without its files; it is published once they are up.
const release = await github("POST", `/repos/${repo}/releases`, {
  tag_name: tag,
  draft: true,
  target_commitish: commit,
  // As a Person reads which Banda it is (ADR 0141, decision 1): `Banda
  // Dev 1763 · 1 Dec`. The tag and the notes say the version whole, and
  // the notes what Banda reads of it (`feed::Notes::read`).
  name: saidOf("Banda Dev", version, date),
  body: notesOf(version, commit, date, subject, prs),
  prerelease: true,
  make_latest: "false",
})
// A file that fails to go up takes the draft with it: a draft left behind
// only waits for a run again of the same number, which may never come.
try {
  for (const file of files) await upload(release, file)
} catch (error) {
  await github("DELETE", `/repos/${repo}/releases/${release.id}`)
  throw error
}
// The line, read again just before it is crossed (ADR 0092, decision 10):
// nothing goes out at or below a release that is out.
const out = (await github("GET", `/repos/${repo}/releases?per_page=100`))
  .filter((r) => !r.draft && r.tag_name.startsWith("v"))
  .map((r) => r.tag_name.slice(1))
const over = inTheWay(version, out)
if (over) {
  await github("DELETE", `/repos/${repo}/releases/${release.id}`)
  throw new Error(`${version} is not above ${over}, which is out.`)
}
try {
  const published = await github(
    "PATCH",
    `/repos/${repo}/releases/${release.id}`,
    {
      draft: false,
    }
  )
  console.log(published.html_url)
} catch (error) {
  // A fallback that has not been needed: the workflow's token has tagged
  // Devs whose commit changes a workflow (v0.1.0-dev.390, v0.1.0-dev.400),
  // as such a commit is on main already. Should GitHub refuse one, that Dev
  // is skipped, and the next push to main is the next.
  const workflows = git(
    "diff-tree",
    "--no-commit-id",
    "--name-only",
    "-r",
    commit
  )
    .split("\n")
    .some((file) => file.startsWith(".github/workflows/"))
  if (!workflows || ![403, 404].includes(error.status)) {
    throw error
  }
  await github("DELETE", `/repos/${repo}/releases/${release.id}`)
  console.log(
    `::warning::${tag} is skipped: its commit changes a workflow, which the workflow's token may not tag.`
  )
  process.exit(0)
}

// A Dev numbered by a run (v0.1.0-dev.N) or by main's count (v0.N.0).
const old = releases
  .filter((r) => r.prerelease && !r.draft)
  .sort((a, b) => b.created_at.localeCompare(a.created_at))
  .slice(KEEP_DEV - 1)
for (const r of old) {
  await github("DELETE", `/repos/${repo}/releases/${r.id}`)
  await github("DELETE", `/repos/${repo}/git/refs/tags/${r.tag_name}`)
  console.log(`${r.tag_name}: removed, older than the last ${KEEP_DEV}`)
}
