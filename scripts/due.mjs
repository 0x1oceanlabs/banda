// Promotes a Stable by itself, each morning (ADR 0194; #3110, slice 4 of
// #3095):
//
//   node scripts/due.mjs [--dry-run] [--cask-to <file>]
//
// It promotes the newest Dev that held: out, above the Stable, published
// 12 hours ago or more, with `ci`, `tests (Windows)`, `macos` and
// `two-way` green at its commit (`saidAt`), by `scripts/promote.mjs`,
// which `--cask-to` is handed to: one promote refuses, before it writes
// anything, is passed over for the next. An
// open issue or PR labelled `hold-stable` holds it: it promotes nothing
// and says which. `--dry-run` names the Dev and changes nothing. It calls
// GitHub with GH_TOKEN, or the token `gh` holds.
import { execFileSync } from "node:child_process"
import { resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { above, numberOf } from "../sdk/contract/src/version.ts"
import {
  REPO,
  TAP,
  caskIn,
  everyRelease,
  githubWith,
  outIn,
  saidAt,
  stablesIn,
  told,
  tokenOf,
  versionOf,
} from "./releases.mjs"

/** How long a Dev is out before it is promoted: the day's merges until
 * the evening are in the next morning's Stable. */
const HELD = 12 * 3600 * 1000
/** The runs a promoted Dev is green in: `ci` is the merge gate, the others
 * are not, so a Dev can be out with one red. `two-way`, the last Stable
 * against it both ways, is one promote.mjs refuses without. */
const RUNS = ["ci.yml", "windows.yml", "macos.yml", "two-way.yml"]
/** The Devs looked at, newest first: a day's are some twenty. */
const LOOKED = 30
/** An open issue or PR with it holds every Stable (ADR 0092, decision 9). */
const HOLD = "hold-stable"

/** The newest Dev of `out` above each of `floors` that held at `now` and
 * that `promote(number)`, `{ ok, text }`, took, with each run's line. A
 * Dev whose runs cannot be read is passed over. */
async function held(github, repo, out, floors, now, promote) {
  const devs = out.filter(
    (release) =>
      floors.every((floor) => above(versionOf(release), floor)) &&
      now - Date.parse(release.published_at) >= HELD
  )
  for (const release of devs.slice(0, LOOKED)) {
    let runs
    try {
      const { sha, commit } = await github(
        "GET",
        `/repos/${repo}/commits/${release.tag_name}`
      )
      const at = { sha, date: commit.committer.date }
      runs = await Promise.all(
        RUNS.map((workflow) => saidAt(github, repo, at, workflow))
      )
    } catch (error) {
      console.error(`${release.tag_name}: ${error.message}`)
      continue
    }
    if (runs.some((run) => run.conclusion !== "success")) continue
    const done = promote(numberOf(versionOf(release)))
    if (!done.ok) continue
    return { release, runs, done: done.text }
  }
  return undefined
}

/** One morning's run: what it did. `promote(number)` is the promotion,
 * or its dry run, as `{ ok, text }`. */
export async function due(github, repo, now, promote, tap = TAP) {
  const holds = await github(
    "GET",
    `/repos/${repo}/issues?labels=${HOLD}&state=open&per_page=10`
  )
  if (holds.length > 0) {
    return `held by ${holds.map((one) => `#${one.number}`).join(", ")}: no Stable today`
  }
  const releases = await everyRelease(github, repo)
  const stable = stablesIn(releases)[0]
  // A cask a run left below the Stable is written first: the Stable that
  // is out, promoted again, finishes what that run left undone.
  const cask = stable && (await caskIn(github, tap))?.version
  if (cask && above(versionOf(stable), cask)) {
    const again = promote(numberOf(versionOf(stable)))
    if (!again.ok) throw new Error(`${stable.name}'s cask was not written`)
    return `${stable.name}'s cask was at ${cask}:\n${again.text.trim()}`
  }
  const floors = [stable && versionOf(stable)].filter(Boolean)
  const found = await held(github, repo, outIn(releases), floors, now, promote)
  if (!found) return "no Dev held: no Stable today"
  return [
    `${found.release.name} held:`,
    ...RUNS.map((workflow, at) => `  ${workflow}: ${found.runs[at].said}`),
    found.done.trim(),
  ].join("\n")
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const said = told(process.argv.slice(2), {
    "dry-run": { type: "boolean" },
    "cask-to": { type: "string" },
  })
  // It takes no Dev's number: `promote.mjs <number>` promotes one.
  if (said.words.length > 0) {
    console.error(
      "due.mjs [--dry-run] [--cask-to <file>]: it picks the Dev itself; promote.mjs <number> promotes one by hand"
    )
    process.exit(1)
  }
  const script = resolve(import.meta.dirname, "promote.mjs")
  const run = (args) => {
    try {
      const text = execFileSync(process.execPath, [script, ...args], {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
      })
      return { ok: true, text }
    } catch (error) {
      console.error(`${args.join(" ")}: ${error.stderr || error.message}`)
      return { ok: false }
    }
  }
  const promote = (number) =>
    run([
      String(number),
      ...(said["dry-run"] ? ["--dry-run"] : []),
      ...(said["cask-to"] ? ["--cask-to", said["cask-to"]] : []),
    ])
  console.log(await due(githubWith(tokenOf()), REPO, Date.now(), promote))
}
