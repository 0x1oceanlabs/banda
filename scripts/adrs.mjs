#!/usr/bin/env node
// Two open PRs that add an ADR of one number are each right alone, and the
// merge queue was the first to hear of it: it refused every group built on
// the second, seven at a time (#5262). So a PR that adds an ADR looks at
// what the other open PRs add. `ci`'s step "No two ADRs share a number"
// holds the rule, in the queue too; this only says it earlier.
//
//   git diff --name-only --diff-filter=AR HEAD^1 HEAD -- docs/adr |
//     node scripts/adrs.mjs <this PR's number>
//
// It calls GitHub with `gh`, and refuses nothing where GitHub says nothing.
import { execFileSync } from "node:child_process"
import { readdirSync, readFileSync } from "node:fs"

/** The number of the ADR at `path`, if it is one. */
const numbered = (path) => path.match(/^docs\/adr\/(\d{4})-.*\.md$/)?.[1]

/** What the PR `me` is told: a line for each ADR of `added` whose number
 * another of `pulls`, the open ones, adds too. The PR opened later gives
 * way, whichever run looks, so never both: it gets an error, the older one
 * a warning, as the later one's run may be over. The same file in both is
 * one ADR, as where a PR takes another's place. `kept` are docs/adr's, this
 * PR's among them. */
export function clashes(me, added, pulls, kept) {
  const others = pulls
    .filter(({ number }) => number !== me)
    .sort((a, b) => a.number - b.number)
  const taken = [...kept, ...others.flatMap((pull) => pull.files)]
  let next = Math.max(...taken.map((path) => Number(numbered(path) ?? 0)))
  return added.flatMap((path) => {
    const number = numbered(path)
    const same = (each) => each !== path && numbered(each) === number
    const other = others.find((pull) => pull.files.some(same))
    if (!other) return []
    if (other.number > me)
      return `::warning file=${path}::#${other.number}, opened after this PR, adds an ADR ${number} too. Its next run tells it to renumber; if it is in the merge queue already, renumber yours.`
    next += 1
    return `::error file=${path}::#${other.number}, opened before this PR, adds an ADR ${number} too: give yours ${String(next).padStart(4, "0")}, the first number no open PR has, and its links with it.`
  })
}

/** The PRs open to main, each with the files it changes: one it does not
 * add is on main, and clashes with none here. Not a fork's, which never
 * reaches the queue (ADR 0038, decision 4) and could take every number.
 * Of a PR of over a hundred files the queue may still be the first to
 * hear. */
function open() {
  const said = execFileSync(
    "gh",
    [
      ...["pr", "list", "--base", "main", "--limit", "100"],
      ...["--json", "number,isCrossRepository,files"],
    ],
    { encoding: "utf8", timeout: 60_000 }
  )
  return JSON.parse(said)
    .filter((pull) => !pull.isCrossRepository)
    .map(({ number, files }) => ({
      number,
      files: files.map(({ path }) => path),
    }))
}

if (import.meta.main) {
  const added = readFileSync(0, "utf8").split("\n").filter(numbered)
  if (added.length > 0) {
    let pulls = []
    try {
      pulls = open()
    } catch (error) {
      const why = String(error.stderr || error.message).split("\n")[0]
      console.log(
        `::warning::The open PRs' ADRs were not read, so a number two of them have is the queue's to find: ${why}`
      )
    }
    const kept = readdirSync("docs/adr").map((file) => `docs/adr/${file}`)
    const said = clashes(Number(process.argv[2]), added, pulls, kept)
    for (const line of said) console.log(line)
    process.exitCode = said.some((line) => line.startsWith("::error")) ? 1 : 0
  }
}
