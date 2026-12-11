#!/usr/bin/env node
// A PR that changes what Banda does says which review it had and that it
// was simplified after (AGENTS.md, "Workflow", steps 4 and 5), in two
// lines of its description:
//
//   Review: high, 7 found, 7 fixed
//   Simplify: done
//
// `medium` at least, and `high` at least for the kernel, the contract and
// the fence (`kernel/`, which holds access too, `sdk/contract/`,
// `platform/fence/`). A PR of documents, mocks or tests alone needs
// neither; it may say `Review: none, documents only`.
//
// A slice's PR, one with a `track:` label that closes an issue, names the
// note its design is in (AGENTS.md, "What is in play"), whatever it
// changes:
//
//   Design: #3022
//
// It holds that the steps are claimed, not that they ran: a session that
// writes the lines without running them is not caught here (#3022).
//
//   BODY="<description>" LABELS="<labels, a line each>" \
//     node scripts/reviewed.mjs < files                  the PR's, a line each
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

const LEVELS = ["low", "medium", "high", "xhigh", "max", "ultra"]

/** Markdown Banda carries: the skill's topics, which Agents are told. */
const CARRIED = [/(^|\/)skill\//, /(^|\/)SKILL\.md$/]

/**
 * A file that does not change what Banda does: documents, mocks, tests.
 * `ci`'s `changes` keeps a list of its own, what runs no checks at all
 * (`code`): the same documents, and tests there are code.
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
const HIGH = [/^kernel\//, /^sdk\/contract\//, /^platform\/fence\//]

/**
 * The first word after `label:` on a line of its own, as `Review: high`,
 * `- **Simplify:** done` or `Design: #3022`: a quote, a list's mark and bold may come before
 * it, but not a box unticked, and the word is on the label's line.
 */
function said(body, label) {
  const line = new RegExp(`^[ \\t>*_-]*${label}:[ \\t*_]*([a-z]+|#\\d+)`, "im")
  return body.match(line)?.[1]?.toLowerCase()
}

/** Why `body` does not hold for `files`, or nothing when it does. */
export function refusal(body, files, labels = []) {
  const why = []
  const slice =
    labels.some((label) => label.startsWith("track:")) &&
    /\b(close[sd]?|fix(e[sd])?|resolve[sd]?):? #\d+/i.test(body)
  if (slice && !said(body, "Design")?.startsWith("#")) {
    why.push(
      'It closes a slice of a track, and its description has no line `Design: #<issue>` that names the note the slice was designed in (AGENTS.md, "What is in play").'
    )
  }
  const does = files.filter(
    (file) =>
      CARRIED.some((carried) => carried.test(file)) ||
      !ASIDE.some((aside) => aside.test(file))
  )
  if (does.length === 0) return why
  const high = does.find((file) => HIGH.some((place) => place.test(file)))
  const want = high ? "high" : "medium"
  const review = said(body, "Review")
  const simplify = said(body, "Simplify")
  const asked = high
    ? `\`high\` at least, as ${high} is the kernel's, the contract's or the fence's`
    : "`medium` at least"
  if (!review) {
    why.push(
      `It changes what Banda does (${does[0]}), and its description has no line \`Review: <level>, <found> found, <fixed> fixed\`: ${asked}.`
    )
  } else if (LEVELS.indexOf(review) < LEVELS.indexOf(want)) {
    why.push(`Its review was \`${review}\`; this change asks for ${asked}.`)
  }
  if (simplify !== "done") {
    why.push(
      "Its description has no line `Simplify: done`: the change is simplified after its review."
    )
  }
  return why
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const files = readFileSync(0, "utf8").split("\n").filter(Boolean)
  const labels = (process.env.LABELS ?? "").split("\n").filter(Boolean)
  const why = refusal(process.env.BODY ?? "", files, labels)
  for (const line of why) console.log(`::error::${line}`)
  if (why.length > 0) {
    console.log(
      '::error::Write the lines in the PR\'s description (AGENTS.md, "What is in play" and "Workflow", steps 4 and 5), then, once this run has ended, `gh run rerun <this run> --failed`, or push.'
    )
    process.exit(1)
  }
}
