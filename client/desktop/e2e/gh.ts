/**
 * A `gh` of the tests' own, for the engine's PATH: GitHub as a test says
 * it stands, with no network and no sign-in.
 */
import { chmodSync, mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { test } from "@playwright/test"

/** How a fake pull request stands on GitHub: its one check's end, or
 * merged. */
type Look = "SUCCESS" | "FAILURE" | "RUNNING" | "MERGED"

/**
 * A folder with a `gh` of the test's own, for the engine's PATH: it
 * answers the pulls App's query (ADR 0076, decision 2) for each pull
 * request of `o/r` it is asked, as `looks` says that number stands.
 */
export function fakeGh(
  looks: Readonly<Record<number, Look>>,
  titles: Readonly<Record<number, string>> = {}
): string {
  return standInGh(String.raw`const looks = ${JSON.stringify(looks)}
const titles = ${JSON.stringify(titles)}
const query = (process.argv.find((arg) => arg.startsWith("query=")) || "").slice(6)
const now = new Date().toISOString()
const node = (number, look = looks[number] || "SUCCESS") => ({
  number, url: "https://github.com/o/r/pull/" + number, title: titles[number] ?? "PR " + number,
  state: look === "MERGED" ? "MERGED" : "OPEN", isDraft: false,
  headRefName: "feat/" + number, baseRefName: "main", additions: 1, deletions: 0,
  updatedAt: now, mergedAt: look === "MERGED" ? now : null, closedAt: null,
  mergeable: "MERGEABLE", reviewDecision: null, autoMergeRequest: null,
  reviewRequests: { nodes: [] },
  commits: { nodes: [{ commit: { statusCheckRollup: { contexts: { nodes: [{
    __typename: "CheckRun", name: "ci", startedAt: now,
    status: look === "RUNNING" ? "IN_PROGRESS" : "COMPLETED",
    conclusion: look === "RUNNING" ? null : look === "MERGED" ? "SUCCESS" : look,
    checkSuite: { workflowRun: { workflow: { name: "CI" } } },
  }] } } } }] },
})
const data = { viewer: { login: "roma" } }
let repo = {}
for (const [, r, p, n] of query.matchAll(/(r\d+): repository|(p\d+): pullRequest\(number: (\d+)\)/g)) {
  if (r) data[r] = repo = {}
  else repo[p] = node(Number(n))
}
// The Pane asks for one pull request without the list's aliases.
const single = query.match(/repository\(.*?\{\s*pullRequest\(number: (\d+)\)/)
if (single) data.repository = { pullRequest: node(Number(single[1])) }
process.stdout.write(JSON.stringify({ data }))
`)
}

/** A folder with a `gh` of the test's own, for the engine's PATH: a node
 * program whose text is `script`. */
export function standInGh(script: string): string {
  // In the run's own folder, which Playwright clears.
  const bin = test.info().outputPath("gh")
  mkdirSync(bin, { recursive: true })
  // A script, not a module as the repository's own files are.
  writeFileSync(join(bin, "package.json"), `{ "type": "commonjs" }`)
  writeFileSync(join(bin, "gh"), `#!${process.execPath}\n${script}`)
  chmodSync(join(bin, "gh"), 0o755)
  return bin
}
