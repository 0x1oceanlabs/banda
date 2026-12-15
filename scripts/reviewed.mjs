#!/usr/bin/env node
// A PR that changes what Banda does says which review it had and that it
// was simplified after (AGENTS.md, "Workflow", steps 4 and 5), in two
// lines of its description:
//
//   Review: high, 7 found, 7 fixed
//   Simplify: done
//
// `medium` at least, and `high` at least for the kernel, the contract,
// access, the fence and the door (`HIGH` below). A PR of documents, mocks
// or tests alone needs neither; it may say `Review: none, documents only`.
//
// A slice's PR, one with a `track:` label that closes an issue, names the
// note its design is in (AGENTS.md, "What is in play"), whatever it
// changes:
//
//   Design: #3022
//
// A PR that changes what Banda does also says what was tried and what
// was not (AGENTS.md, "What is in play": a slice is done when it was
// tried), a line for each thing, so a release's hand list can be read
// from them (#3454, #3455):
//
//   Tried: the quiet tell's test and banda-agents whole, devbox, ea684249a
//   Not tried: a real Harness
//   Not tried: nothing
//
// CI holds that the steps are claimed, not that they ran. In Claude Code,
// the repository's `.claude/settings.json` holds more, with this script
// as two hooks (`--hook`), Roma's choice of 2026-12-11 (#3022):
//
// - after the Skill tool ran `code-review` or `simplify`, it writes the
//   record itself, the branch, the commit, the skill and its level, in
//   the checkout's git folder (`banda/reviewed.jsonl`), not in its tree;
// - before a Bash call that opens the branch's PR or arms its merge
//   (`gh pr create`, `gh pr merge`), it reads the branch's files from its
//   merge base with origin/main: one that changes what Banda does, with
//   no record of a review at its level and of a simplify after it on
//   this branch, is refused (exit 2) with what to run. A merge of
//   another branch's PR, as the central session's by Roma's word, passes.
//
// Its limits: a hook holds Claude Code alone, and Codex only CI's lines.
// A record says the skill ran on the branch, not that what it found was
// fixed: `code-review` runs forked, and its record is written once it
// has ended; `simplify` runs in the session, and its record as it
// starts. A command the Person types, as `/code-review high`, is no
// Skill call and leaves none, nor does a review with no level named or
// of another PR. A review counts for the code that came after it on the
// branch too. Records go by the branch's name, so a renamed branch
// has none and a name used again keeps the old ones; the hook reads the
// folder the session is in, not one a command `cd`s to. A hook that
// cannot tell, out of git or gh, lets the call go. A record is not tied
// to a commit, as a rebase before the PR writes them again: a review of
// the first commit stands for the twenty after it, which the central
// session's daily reading of the diffs is left to see. The hook reads
// every Bash call, with no `if` before it: whether an `if` sees into a
// command of several was not tried. It costs some 23 ms a call.
//
//   BODY="<description>" LABELS="<labels, a line each>" \
//     node scripts/reviewed.mjs < files                  the PR's, a line each
//   node scripts/reviewed.mjs --hook < event             Claude Code's hook's
import { execFileSync } from "node:child_process"
import { appendFileSync, mkdirSync, readFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { calls, GH, START } from "./calls.mjs"

const LEVELS = ["low", "medium", "high", "xhigh", "max", "ultra"]

/** Markdown Banda carries: the skill's topics, which Agents are told. */
const CARRIED = [/(^|\/)skill\//, /(^|\/)SKILL\.md$/]

/**
 * A file that does not change what Banda does: documents, mocks, tests.
 * `ci`'s `changes` keeps a narrower list of its own, what runs no checks
 * at all (`code`, ci.yml says which).
 */
const ASIDE = [
  /\.md$/,
  /^docs\//,
  /^site\//,
  /^vercel\.json$/,
  /(^|\/)(tests|e2e)\//,
  /\.(test|spec)\.[cm]?[jt]sx?$/,
]

/** Where the review is `high` at least. */
const HIGH = [
  /^kernel\//,
  /^sdk\/contract\//,
  // Who may do what: the rights' table, and the fence an Agent runs in.
  /^engine\/src\/rights\.tsv$/,
  /^engine\/src\/fence\.rs$/,
  /^platform\/fence\//,
  /^platform\/environments\/src\/fenced\.rs$/,
  // The door: who is paired, invited or a member's device, and the
  // console that pairs one.
  /^platform\/network\/engine\/src\//,
  /^engine\/src\/devices\.rs$/,
  // The roads to another machine's door, which prove its host key and
  // come in by this one's: the network's, a message's, a team's, a
  // Task's move, the CLI's pairing.
  /^engine\/src\/(meet|peers|team|reach|there)\.rs$/,
]

/**
 * What `body` says after `label:` on each line of the label's own, as
 * `Review: high`, `- **Simplify:** done` or `Design: #3022`, its marks of
 * bold taken out: a quote, a list's mark and bold may come before the
 * label, but not a box unticked, and what it says is on the label's line.
 */
export function lines(body, label) {
  const line = new RegExp(`^[ \\t>*_-]*${label}[*_]*:(.*)$`, "gim")
  return [...body.matchAll(line)].map(([, what]) =>
    what.replace(/[*_]/g, "").trim()
  )
}

/** The first word `body` says after `label:`, as `high` or `#3022`. */
const said = (body, label) =>
  lines(body, label)[0]
    ?.match(/^([a-z]+|#\d+)/i)?.[1]
    ?.toLowerCase()

/**
 * Whether what a line says is something: a word or a number, not marks
 * alone nor the form's own `<what>` left as it was.
 */
export const says = (what) =>
  !what.startsWith("<") && /[\p{L}\p{N}]/u.test(what)

/** Whether a line of `label:` says something. */
const has = (body, label) => lines(body, label).some(says)

/**
 * What `files` ask of a review: the first that changes what Banda does,
 * and the level it asks for, or nothing for documents, mocks and tests.
 */
export function weigh(files) {
  const does = files.filter(
    (file) =>
      CARRIED.some((carried) => carried.test(file)) ||
      !ASIDE.some((aside) => aside.test(file))
  )
  if (does.length === 0) return undefined
  const high = does.find((file) => HIGH.some((place) => place.test(file)))
  return high ? { file: high, want: "high" } : { file: does[0], want: "medium" }
}

/** How `want` reads in a refusal. */
const asked = ({ file, want }) =>
  want === "high"
    ? `\`high\` at least, as ${file} is in a place that asks for it (\`HIGH\` in scripts/reviewed.mjs: the kernel, the contract, access, the fence, the door)`
    : "`medium` at least"

const below = (level, want) => LEVELS.indexOf(level) < LEVELS.indexOf(want)

/** Why `body` does not hold for `files`, or nothing when it does. */
export function refusal(body, files, labels = []) {
  const why = []
  const slice =
    labels.some((label) => label.startsWith("track:")) &&
    /\b(close[sd]?|fix(e[sd])?|resolve[sd]?):? #\d+/i.test(body)
  if (slice && !said(body, "Design")?.startsWith("#")) {
    why.push(
      'It closes a slice of a track, and its description has no line `Design: #<issue>` that names the note the slice was designed in (AGENTS.md, "What is in play"). For a bug\'s fix the note is its cause and the one place it is fixed, a comment on that issue itself: `Design: #<the same issue>`.'
    )
  }
  const weight = weigh(files)
  if (!weight) return why
  const review = said(body, "Review")
  const simplify = said(body, "Simplify")
  if (!review) {
    why.push(
      `It changes what Banda does (${weight.file}), and its description has no line \`Review: <level>, <found> found, <fixed> fixed\`: ${asked(weight)}.`
    )
  } else if (below(review, weight.want)) {
    why.push(
      `Its review was \`${review}\`; this change asks for ${asked(weight)}.`
    )
  }
  if (simplify !== "done") {
    why.push(
      "Its description has no line `Simplify: done`: the change is simplified after its review."
    )
  }
  if (!has(body, "Tried") || !has(body, "Not tried")) {
    why.push(
      "Its description does not say what was tried. Add two lines to it, each filled in: `Tried: <what>, <machine>, <build or commit>` and `Not tried: <what>` (or `Not tried: nothing`)."
    )
  }
  return why
}

/**
 * The skill a Skill call ran, without its plugin's name, and the level
 * its arguments name; none for a review of another target, as a PR's
 * number, which is no review of this branch.
 */
export function skillOf(input) {
  const skill = String(input?.skill ?? "")
    .split(":")
    .pop()
  const words = String(input?.args ?? "")
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word && !word.startsWith("-"))
  if (skill === "code-review" && words.some((word) => !LEVELS.includes(word)))
    return { skill: "" }
  return { skill, level: words.find((word) => LEVELS.includes(word)) ?? "" }
}

/**
 * Why the branch's PR may not open or arm yet, by `records` of the skills
 * run on it, oldest first; nothing when it may.
 */
export function unready(files, records) {
  const weight = weigh(files)
  if (!weight) return undefined
  const at = records.findLastIndex(
    ({ skill, level }) => skill === "code-review" && !below(level, weight.want)
  )
  const run = `\`/code-review ${weight.want}\`, then \`/simplify\``
  if (at < 0) {
    return `This branch changes what Banda does (${weight.file}), and no review at its level, with the level named, ran on it here: it asks for ${asked(weight)}. Run ${run}, fix what they find, then this again (AGENTS.md, "Workflow", steps 4 and 5).`
  }
  if (!records.slice(at + 1).some(({ skill }) => skill === "simplify")) {
    return `This branch had its review, but no \`/simplify\` after it. Run \`/simplify\`, then this again (AGENTS.md, "Workflow", step 5).`
  }
  return undefined
}

/** A call that opens a PR or arms a merge, at the start of a command. */
const GATES = new RegExp(
  `${START}${GH}pr\\s+(create|merge)\\b([^;&|\`)\\n]*)`,
  "g"
)

/**
 * Each call in a Bash command that opens a PR or arms a merge (`gh pr
 * create`, `gh pr merge` but `--disable-auto`), at the start of a command
 * of its own and not in quoted text or a heredoc's body ([`calls`]): the
 * PR it names, as a number, a link or a branch, or "" for the branch's
 * own.
 */
export function gates(command) {
  return [...calls(command).matchAll(GATES)]
    .filter(
      ([, verb, rest]) => verb === "create" || !/--disable-auto\b/.test(rest)
    )
    .map(({ 0: call, 1: verb, 2: rest, index }) => {
      if (verb === "create") return { pr: "" }
      // The PR it names, read as written where the call is.
      const end = index + call.length
      return { pr: named(command.slice(end - rest.length, end)) }
    })
}

/** gh pr merge's flags that take a value. */
const VALUED = new Set([
  "-R",
  "--repo",
  "-t",
  "--subject",
  "-b",
  "--body",
  "-F",
  "--body-file",
  "-A",
  "--author-email",
  "--match-head-commit",
])

/** The PR a `gh pr merge` names among its flags, or "" for the branch's. */
function named(rest) {
  const words = rest.trim().split(/\s+/).filter(Boolean)
  for (let at = 0; at < words.length; at++) {
    if (VALUED.has(words[at])) at++
    else if (!words[at].startsWith("-")) return words[at]
  }
  return ""
}

function hook(event) {
  const run = (program, ...args) =>
    execFileSync(program, args, {
      cwd: event.cwd,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }).trim()
  const skill = event.tool_name === "Skill" && skillOf(event.tool_input)
  const calls =
    event.tool_name === "Bash"
      ? gates(String(event.tool_input?.command ?? ""))
      : []
  if (!["code-review", "simplify"].includes(skill?.skill) && calls.length === 0)
    return
  const branch = run("git", "branch", "--show-current")
  const kept = resolve(
    event.cwd,
    run("git", "rev-parse", "--git-path", "banda/reviewed.jsonl")
  )
  if (skill) {
    const commit = run("git", "rev-parse", "HEAD")
    mkdirSync(dirname(kept), { recursive: true })
    const record = {
      branch,
      commit,
      ...skill,
      at: new Date().toISOString(),
    }
    appendFileSync(kept, `${JSON.stringify(record)}\n`)
    return
  }
  const head = (pr) =>
    run("gh", "pr", "view", pr, "--json", "headRefName", "-q", ".headRefName")
  if (!branch || !calls.some(({ pr }) => !pr || head(pr) === branch)) return
  const base = run("git", "merge-base", "HEAD", "origin/main")
  const files = run("git", "diff", "--name-only", "--no-renames", base, "HEAD")
    .split("\n")
    .filter(Boolean)
  let records = []
  try {
    records = readFileSync(kept, "utf8")
      .split("\n")
      .filter(Boolean)
      .map((line) => JSON.parse(line))
  } catch {
    // None yet.
  }
  const why = unready(
    files,
    records.filter((record) => record.branch === branch)
  )
  if (why) {
    process.stderr.write(`${why}\n`)
    process.exit(2)
  }
}

// The hook is run as `reviewed.mjs --hook`, which no importer passes; it
// is not read through `argv[1]`, which differs from this file's URL when
// the script is reached through a link (#3625).
if (process.argv[2] === "--hook") {
  try {
    hook(JSON.parse(readFileSync(0, "utf8")))
  } catch {
    // Out of git, gh or a branch, the hook cannot tell: CI's lines hold.
  }
} else if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const files = readFileSync(0, "utf8").split("\n").filter(Boolean)
  const labels = (process.env.LABELS ?? "").split("\n").filter(Boolean)
  const why = refusal(process.env.BODY ?? "", files, labels)
  for (const line of why) console.log(`::error::${line}`)
  if (why.length > 0) {
    const run = process.env.GITHUB_RUN_ID ?? "<this run>"
    console.log(
      `::error::Write the lines in the PR's description (AGENTS.md, "What is in play" and "Workflow", steps 4, 5 and 7), then, once this run has ended, \`gh run rerun ${run} --failed\`, or push.`
    )
    process.exit(1)
  }
}
