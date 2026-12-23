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

/** Whether `one` keeps its number and `other` gives way. The same answer
 * from either's run, so never both renumber: the one likelier to merge
 * first, which is in the queue, or armed earlier, or older. */
export function keeps(one, other) {
  const rank = ({ number, queued, armed }) => [
    queued ? 0 : 1,
    armed ? Date.parse(armed) : Infinity,
    number,
  ]
  const [a, b] = [rank(one), rank(other)]
  const at = a.findIndex((each, i) => each !== b[i])
  return a[at] < b[at]
}

/** What the PR `me` is told: a line for each ADR of `added` whose number
 * an open PR of `pulls` has before it. `kept` are the ADRs in docs/adr. */
export function clashes(me, added, pulls, kept) {
  const mine = pulls.find((pull) => pull.number === me) ?? { number: me }
  const others = pulls.filter((pull) => pull.number !== me)
  const taken = [...kept, ...others.flatMap((pull) => pull.added)]
    .map(numbered)
    .filter(Boolean)
  let next = Math.max(0, ...taken.map(Number))
  return added.flatMap((path) => {
    const number = numbered(path)
    const first = others.find(
      (pull) =>
        number &&
        pull.added.some((each) => numbered(each) === number) &&
        keeps(pull, mine)
    )
    if (!first) return []
    next += 1
    return `::error file=${path}::#${first.number} adds an ADR ${number} too, and is before this PR: give yours ${String(next).padStart(4, "0")}, the first number no open PR has, and its links with it.`
  })
}

/** The open PRs, each with the ADRs it adds. A PR's first hundred files
 * are read: of a longer one the queue may still be the first to hear. */
function open() {
  const [owner, name] = process.env.GITHUB_REPOSITORY.split("/")
  const query = `query($owner: String!, $name: String!) {
    repository(owner: $owner, name: $name) {
      pullRequests(states: OPEN, first: 100, orderBy: {field: CREATED_AT, direction: DESC}) {
        nodes {
          number
          autoMergeRequest { enabledAt }
          mergeQueueEntry { enqueuedAt }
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
    queued: pull.mergeQueueEntry !== null,
    armed: pull.autoMergeRequest?.enabledAt,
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
