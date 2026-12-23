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
import { pathToFileURL } from "node:url"

/** The number of the ADR at `path`, if it is one. */
const numbered = (path) => path.match(/^docs\/adr\/(\d{4})-.*\.md$/)?.[1]

/** What the PR `me` is told: a line for each ADR of `added` whose number
 * an older PR of `pulls`, the open ones, adds too. The later opened gives
 * way, whichever run looks, so never both. The same file in both is one
 * ADR, as where a PR takes another's place. `kept` are docs/adr's. */
export function clashes(me, added, pulls, kept) {
  const others = pulls.filter(({ number }) => number !== me)
  const taken = [...kept, ...added, ...others.flatMap((pull) => pull.added)]
  let next = Math.max(...taken.map((path) => Number(numbered(path) ?? 0)))
  return added.flatMap((path) => {
    const number = numbered(path)
    const same = (each) => each !== path && numbered(each) === number
    const first = others.find(
      (pull) => number && pull.number < me && pull.added.some(same)
    )
    if (!first) return []
    next += 1
    return `::error file=${path}::#${first.number}, opened before this PR, adds an ADR ${number} too: give yours ${String(next).padStart(4, "0")}, the first number no open PR has, and its links with it.`
  })
}

/** The open PRs, each with the ADRs it adds. A PR's first hundred files
 * are read: of a longer one the queue may still be the first to hear, and
 * so of an older PR whose ADR came after the later one's run. */
function open() {
  const [owner, name] = process.env.GITHUB_REPOSITORY.split("/")
  const query = `query($owner: String!, $name: String!) {
    repository(owner: $owner, name: $name) {
      pullRequests(states: OPEN, first: 100, orderBy: {field: CREATED_AT, direction: DESC}) {
        nodes {
          number
          files(first: 100) { nodes { path changeType } }
        }
      }
    }
  }`
  const said = execFileSync(
    "gh",
    [
      ...["api", "graphql", "-f", `query=${query}`],
      ...["-f", `owner=${owner}`, "-f", `name=${name}`],
    ],
    { encoding: "utf8", timeout: 60_000 }
  )
  return JSON.parse(said).data.repository.pullRequests.nodes.map((pull) => ({
    number: pull.number,
    added: (pull.files?.nodes ?? [])
      .filter(({ changeType }) => /^(ADDED|RENAMED)$/.test(changeType))
      .map(({ path }) => path),
  }))
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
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
    process.exitCode = said.length > 0 ? 1 : 0
  }
}
