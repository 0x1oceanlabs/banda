#!/usr/bin/env node
// No session waits on GitHub by asking it again and again (#3457). Every
// session spends one token of Roma's, and a loop of `gh run watch` or
// `gh api …/actions/…` cut every other session off from GitHub's Actions
// API on 2026-12-14. The road is Banda's: it wakes a Task as its pull
// request's checks end, it conflicts, someone comments or reviews, or it
// is merged or closed; for anything else slow, the Task is put off with
// `later`.
//
// In Claude Code the repository's `.claude/settings.json` runs this
// before each Bash call (`--hook`). It refuses the call (exit 2) and
// names the road when the command:
//
// - watches a run or a PR's checks: `gh run watch`, `gh pr checks
//   --watch`, or `watch … gh …`;
// - or loops (`while`, `until`, `for`) over a body that sleeps and asks
//   GitHub what a run, a check or a PR is: `gh run`, `gh pr checks`,
//   `view`, `status` or `list`, or `gh api`.
//
// A single `gh run view` or `gh run list` passes, as does `gh event
// listen`, which asks once and is told. What is quoted or a heredoc's
// body is words, not calls, but for a `$(…)` in double quotes: a commit
// message may name `gh run watch`. A call is read where a command
// starts, as after `;`, `&&`, `|`, `(`, a newline, `do`, `then`, `if`,
// `!` or a wrapper as `timeout 600`. Its limits: a hook holds Claude Code
// alone, and Codex only these words; `bash -c "gh run watch"` is words
// to it; a hook that cannot read its event lets the call go.
//
//   node scripts/polls.mjs --hook < event      Claude Code's hook's
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

/**
 * Where a command starts: after a separator, a newline or a keyword, past
 * `!`, variables set for it and the wrappers that run it.
 */
const START = String.raw`(?:^|[;&|({]|\n|\b(?:do|then|else|if|elif|while|until)\s)\s*(?:!\s+)?(?:\w+=\S*\s+)*(?:(?:env|command|time|nohup|timeout\s+\S+|xargs(?:\s+-\S+)*)\s+)*`
/** gh and the flags before its command, as `-R owner/repo`. */
const GH = String.raw`gh\s+(?:-{1,2}[\w-]+(?:[= ]\S+)?\s+)*`

const WATCHES = [
  new RegExp(`${START}${GH}run\\s+watch\\b`),
  new RegExp(`${START}${GH}pr\\s+checks\\b[^;&|\\n]*--watch\\b`),
  new RegExp(`${START}watch\\b[^;&|\\n]*\\bgh\\s`),
]
const LOOP = new RegExp(`${START}(?:while|until|for)\\s`, "g")
/** A loop's start or its end, where a command starts. */
const NESTS = new RegExp(`${START}(while|until|for|done)\\b`, "g")
const SLEEPS = new RegExp(`${START}sleep\\s`)
const ASKS = new RegExp(
  `${START}${GH}(?:run|pr\\s+(?:checks|view|status|list)|api)\\b`
)

/** The road, as the refusal says it. */
const ROAD =
  "Banda wakes your Task when its pull request's checks end, it conflicts, someone comments or reviews, or it is merged or closed: end your turn. For anything else slow, put the Task off with `later`. Asking GitHub again and again spends the one token every session shares (#3457)."

/** Why `said` waits on GitHub by asking it again and again, or null. */
export function polls(said) {
  const command = calls(said)
  if (WATCHES.some((watch) => watch.test(command)))
    return `This watches GitHub, which asks it again and again. ${ROAD}`
  for (const loop of command.matchAll(LOOP)) {
    const body = command.slice(loop.index + loop[0].length)
    let depth = 1
    let end = body.length
    for (const nest of body.matchAll(NESTS)) {
      depth += nest[1] === "done" ? -1 : 1
      if (depth === 0) {
        end = nest.index
        break
      }
    }
    const inside = body.slice(0, end)
    if (SLEEPS.test(inside) && ASKS.test(inside))
      return `This waits on GitHub in a loop. ${ROAD}`
  }
  return null
}

/**
 * `command` with its words blanked: what is in single quotes, a heredoc's
 * body, and what is in double quotes but a `$(…)` there, which runs.
 */
function calls(command) {
  const lines = command.split("\n")
  const out = []
  let quote = null
  // How deep in a `$(…)` inside double quotes; 0 outside one.
  let inner = 0
  for (let at = 0; at < lines.length; at++) {
    const line = lines[at]
    let kept = ""
    for (let i = 0; i < line.length; i++) {
      const c = line[i]
      if (quote === "'") {
        if (c === "'") {
          quote = null
          kept += c
        } else kept += " "
      } else if (quote === '"' && inner === 0) {
        if (c === "\\") {
          kept += "  "
          i++
        } else if (c === '"') {
          quote = null
          kept += c
        } else if (c === "$" && line[i + 1] === "(") {
          inner = 1
          kept += "$("
          i++
        } else kept += " "
      } else {
        if (quote === '"' && c === "(") inner++
        else if (quote === '"' && c === ")") inner--
        else if (quote === null && (c === "'" || c === '"')) quote = c
        kept += c
      }
    }
    out.push(kept)
    // A heredoc's body is words, to the line that ends it: its `<<` is
    // read where it is not quoted, its name as written.
    const from = kept.indexOf("<<")
    const heredoc = from >= 0 && /^<<-?\s*(['"]?)(\w+)\1/.exec(line.slice(from))
    if (heredoc) {
      const close = lines.findIndex(
        (next, n) => n > at && next.trim() === heredoc[2]
      )
      at = close < 0 ? lines.length : close
    }
  }
  return out.join("\n")
}

if (process.argv[2] === "--hook") {
  let command = ""
  try {
    const event = JSON.parse(readFileSync(0, "utf8"))
    if (event.tool_name === "Bash")
      command = String(event.tool_input?.command ?? "")
  } catch {
    // An event it cannot read: the call goes.
  }
  const why = polls(command)
  if (why) {
    process.stderr.write(`${why}\n`)
    process.exit(2)
  }
} else if (process.argv[1] === fileURLToPath(import.meta.url)) {
  console.error("usage: node scripts/polls.mjs --hook < event")
  process.exit(1)
}
