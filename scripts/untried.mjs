// What a Stable's PRs left untried, a hand list read from their
// descriptions' `Not tried:` lines (AGENTS.md, "What is in play"; #3455).
// `scripts/promote.mjs` prints it for the PRs a Stable takes, in its dry
// run too, so the morning run's summary (due.yml) holds it. By hand:
//
//   node scripts/untried.mjs [<from> [<to>]]
//
// reads the PRs main took after `<from>` up to `<to>`, releases as a
// Person reads them, `3502`, or their versions: by default after the
// Stable that is out up to the newest Dev, what the next Stable takes.
//
// It prints, grouped by `track:` label, each `Not tried:` line that names
// something, with its PR. A PR whose line is bare, with its list below,
// or from before the lines (#3454) and saying "tried" in free words, is
// listed to be read by hand; one that says neither, as a change to
// documents alone, is left out. A `Tried:` line is not read: what only
// Roma can try is written as `Not tried:`. `--repo` names a scratch
// repository. It calls GitHub with GH_TOKEN, or the token `gh` holds.
import { fileURLToPath } from "node:url"

import { above, saidOf } from "../sdk/contract/src/version.ts"
import {
  REPO,
  everyRelease,
  githubWith,
  outIn,
  prsBetween,
  stablesIn,
  tokenOf,
  told,
  versionMeant,
  versionOf,
} from "./releases.mjs"
import { lines } from "./reviewed.mjs"

/** A `Not tried:` line that names something: not `nothing`, nor the
 * form's own `<what>` left as it was. */
const meant = (what) =>
  !what.startsWith("<") &&
  /[\p{L}\p{N}]/u.test(what) &&
  !/^nothing\b/i.test(what)

/** The hand list of `prs`, as `prsBetween` gives them, under `head`. */
export function handList(head, prs) {
  const tracks = new Map()
  const byHand = []
  for (const pr of prs) {
    const body = pr.body ?? ""
    const said = lines(body, "Not tried")
    const untried = said.filter(meant)
    if (untried.length === 0) {
      // A bare label with its list below, or free words from before.
      const free =
        said.length === 0 &&
        lines(body, "Tried").length === 0 &&
        /\btried\b/i.test(body)
      if (free || said.includes("")) {
        byHand.push(`- #${pr.number} ${pr.title}`)
      }
      continue
    }
    const track =
      pr.labels
        .filter((name) => name.startsWith("track:"))
        .sort()
        .join(", ") || "no track"
    const list = tracks.get(track) ?? []
    list.push(...untried.map((what) => `- #${pr.number} ${what}`))
    tracks.set(track, list)
  }
  const out = [`${head}, ${prs.length} PR${prs.length === 1 ? "" : "s"}.`]
  for (const track of [...tracks.keys()].sort()) {
    out.push("", `**${track}**`, ...tracks.get(track))
  }
  if (byHand.length > 0) {
    out.push("", "**Read by hand**, not in a line each:", ...byHand)
  }
  if (tracks.size === 0 && byHand.length === 0) out.push("", "Nothing.")
  return out.join("\n")
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const said = told(process.argv.slice(2), { repo: { type: "string" } })
  const repo = said.repo ?? REPO
  const github = githubWith(tokenOf())
  const releases = await everyRelease(github, repo)
  const named = (number) => {
    const version = versionMeant(number)
    const release = releases.find((one) => versionOf(one) === version)
    if (!release) throw new Error(`no release out is ${number}`)
    return release
  }
  const from = said.words[0] ? named(said.words[0]) : stablesIn(releases)[0]
  const to = said.words[1] ? named(said.words[1]) : outIn(releases)[0]
  if (!from || !to) throw new Error("no two releases to read between")
  if (!above(versionOf(to), versionOf(from))) {
    throw new Error(`${to.tag_name} is not above ${from.tag_name}`)
  }
  const name = (release) => saidOf("Banda", versionOf(release))
  const prs = await prsBetween(github, repo, from.tag_name, to.tag_name)
  console.log(handList(`Not tried after ${name(from)} up to ${name(to)}`, prs))
}
