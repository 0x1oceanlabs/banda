// Proposes a Stable to Roma, each day (#3110, slice 4 of #3095):
//
//   node scripts/due.mjs
//
// It names the newest Dev that held: out, above the Stable, published a
// day ago or more, with `ci`, `tests (Windows)` and `macos` green at its
// commit (`saidAt`), and promote's own dry run whole. It keeps one open
// issue, labelled `stable-due`: it opens one, writes a newer Dev into the
// one open, and closes it once the Stable is at its Dev or above. It
// promotes nothing: Roma's yes does, by `scripts/promote.mjs` (ADR 0141,
// decision 2). It calls GitHub with GH_TOKEN, or the token `gh` holds.
import { execFileSync } from "node:child_process"
import { resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { above, numberOf } from "../sdk/contract/src/version.ts"
import {
  REPO,
  everyRelease,
  githubWith,
  outIn,
  saidAt,
  stablesIn,
  tokenOf,
  versionOf,
} from "./releases.mjs"

/** How long a Dev is out before it is proposed. */
const HELD = 24 * 3600 * 1000
/** The runs a proposed Dev is green in: `ci` is the merge gate, the other
 * two are not, so a Dev can be out with one red. */
const RUNS = ["ci.yml", "windows.yml", "macos.yml"]
/** The Devs looked at, newest first: a day's are some twenty. */
const LOOKED = 30
const LABEL = "stable-due"
/** Where the issue keeps the version it proposes. */
const MARK = /<!-- stable-due (\S+) -->/

/** The newest Dev of `releases` that held at `now`, with each run's line
 * and promote's dry run, which `tried(number)` gives as `{ ok, text }`. */
async function held(github, repo, releases, now, tried) {
  const stable = stablesIn(releases)[0]
  const devs = outIn(releases).filter(
    (release) => !stable || above(versionOf(release), versionOf(stable))
  )
  for (const release of devs.slice(0, LOOKED)) {
    if (now - Date.parse(release.published_at) < HELD) continue
    const { sha, commit } = await github(
      "GET",
      `/repos/${repo}/commits/${release.tag_name}`
    )
    const at = { sha, date: commit.committer.date }
    const runs = await Promise.all(
      RUNS.map((workflow) => saidAt(github, repo, at, workflow))
    )
    if (runs.some((run) => run.conclusion !== "success")) continue
    const dry = tried(numberOf(versionOf(release)))
    if (!dry.ok) continue
    return { release, runs, dry: dry.text }
  }
  return undefined
}

/** The issue's text for `found`. */
function bodyOf({ release, runs, dry }) {
  const version = versionOf(release)
  const number = numberOf(version)
  return [
    `${release.name} has been out a day, with \`ci\`, \`tests (Windows)\` and \`macos\` green at its commit: it can be the Stable.`,
    "",
    ...RUNS.map((workflow, at) => `- \`${workflow}\`: ${runs[at].said}`),
    "",
    `\`node scripts/promote.mjs ${number} --dry-run\` says:`,
    "",
    "```",
    dry.trim(),
    "```",
    "",
    `To make it the Stable, Roma says so to an Agent, which runs \`node scripts/promote.mjs ${number}\` (ADR 0141, decision 2). A newer Dev that holds takes this issue's place, and it closes once the Stable is at ${number} or above (#3110).`,
    "",
    `<!-- stable-due ${version} -->`,
    "",
    "Made in [Banda](https://banda.so)",
  ].join("\n")
}

/** One day's run: what it did, in a line. */
export async function due(github, repo, now, tried) {
  const releases = await everyRelease(github, repo)
  const stable = stablesIn(releases)[0]
  const open = await github(
    "GET",
    `/repos/${repo}/issues?labels=${LABEL}&state=open&per_page=10`
  )
  const issue = open[0]
  const proposed = issue && MARK.exec(issue.body ?? "")?.[1]
  if (issue && proposed && stable && !above(proposed, versionOf(stable))) {
    await github("POST", `/repos/${repo}/issues/${issue.number}/comments`, {
      body: `${stable.name} is out: done.\n\nMade in [Banda](https://banda.so)`,
    })
    await github("PATCH", `/repos/${repo}/issues/${issue.number}`, {
      state: "closed",
      state_reason: "completed",
    })
    return `closed #${issue.number}: ${stable.name} is out`
  }
  const found = await held(github, repo, releases, now, tried)
  if (!found) return "no Dev held"
  const version = versionOf(found.release)
  const title = `A Stable is due: ${found.release.name}`
  if (!issue) {
    const made = await github("POST", `/repos/${repo}/issues`, {
      title,
      body: bodyOf(found),
      labels: [LABEL, "waits-roma"],
    })
    return `opened #${made.number} for ${version}`
  }
  if (proposed && !above(version, proposed)) {
    return `#${issue.number} has ${proposed} already`
  }
  await github("PATCH", `/repos/${repo}/issues/${issue.number}`, {
    title,
    body: bodyOf(found),
  })
  return `wrote ${version} into #${issue.number}`
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const promote = resolve(import.meta.dirname, "promote.mjs")
  const tried = (number) => {
    try {
      const text = execFileSync(
        process.execPath,
        [promote, String(number), "--dry-run"],
        { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }
      )
      return { ok: true, text }
    } catch (error) {
      console.error(`${number}: ${error.stderr || error.message}`)
      return { ok: false }
    }
  }
  console.log(await due(githubWith(tokenOf()), REPO, Date.now(), tried))
}
