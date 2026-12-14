#!/usr/bin/env node
// The lists that only fall (AGENTS.md, "Borders are held by checks"),
// held by one check: a list a test keeps of the cases it allows, a count or
// a ceiling, rises only with Roma's word.
//
// A list is marked by a comment of its own on the line above it, or above
// its comment's end: `// list: <name>`, ` * list: <name>` or `# list: <name>`.
// What the marker measures is the first line of code below it:
//
// - a literal it opens (`= [`, `&[`, `new Set([`): its entries, each line
//   that starts one; its strings, nested ones too; and the sum of the
//   numbers that end the entries, as in `("act.rs", 1),`. Any rising is a
//   rise; a measure the base has not, as a list that came onto many lines
//   gains, is none.
// - a literal on that line alone, as `= ["a", "b"]` or `= []`: its strings.
// - a line with no literal: its first number, as in `const LINES = 161`.
// - with `lines` after the name: each line of the file that is not blank
//   or a comment, as in ci/quarantine.txt.
//
// A list that rises, or whose marker goes, needs a commit of its PR with a
// trailer that names it and Roma's word, where he gave it:
// `List-Raise: <name>, <Roma's word>`. The word is one of three forms, and
// any other is refused (#3388):
//
// - `Roma <YYYY-MM-DD>, <where>` or `Roma <YYYY-MM-DD>: «<his words>» (<where>)`;
// - `ADR <n>, accepted by Roma <YYYY-MM-DD>`, an ADR the index calls standing;
// - a link to a comment on GitHub, `…/issues/<n>#issuecomment-<id>`.
//
// The check holds the word's form, not its truth: ci/watch.sh brings each
// week's rises to Roma, who reads them.
//
//   node scripts/lists.mjs             against the merge base with origin/main
//   node scripts/lists.mjs --base REV  against REV, as `ci` runs it (HEAD^1, main)
//   LIST_RAISE="<trailers>" node scripts/lists.mjs …   the trailers' values, a line each
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { dayOf } from "../sdk/contract/src/version.ts"

const git = (...args) =>
  execFileSync("git", args, { encoding: "utf8" }).trimEnd()

const MARKER =
  /^\s*(?:\/\/\/?|\*|#)\s*list:\s*([a-z0-9][a-z0-9-]*)(\s+lines)?\s*$/
const COMMENT = /^\s*(?:$|\/\/|\/\*|\*|#)/
const STRING =
  String.raw`"(?:[^"\\]|\\.)*"|'(?:[^'\\\n]|\\.)*'|` + "`(?:[^`\\\\]|\\\\.)*`"
const STRINGS = new RegExp(STRING, "g")
// A line up to its `//` comment, its strings whole.
const CODE = new RegExp(String.raw`^(?:${STRING}|[^"'\x60/]|\/(?!\/))*`)
const NUMBER = /(?<![\w.])\d[\d_]*(?![\w.])/
const ENDING = /[,:]\s*(\d[\d_]*)\s*[\])}]*\s*,?\s*$/

const code = (line = "") => CODE.exec(line)[0]
const strings = (line) => code(line).match(STRINGS)?.length ?? 0
const number = (text) => Number(text.replaceAll("_", ""))

// The brackets a line opens less those it closes, outside its strings and
// its comment.
function depth(line) {
  let depth = 0
  for (const char of code(line).replace(STRINGS, "")) {
    if ("([{".includes(char)) depth++
    else if (")]}".includes(char)) depth--
  }
  return depth
}

// What a marker measures, from the first line of code below it.
function measures(lines, at, wholeFile) {
  if (wholeFile) {
    return { entries: lines.filter((line) => !COMMENT.test(line)).length }
  }
  let start = at + 1
  while (start < lines.length && COMMENT.test(lines[start])) start++
  const first = lines[start] ?? ""
  if (depth(first) > 0) {
    let open = depth(first)
    const found = { entries: 0, strings: 0, sum: 0 }
    for (let i = start + 1; i < lines.length && open > 0; i++) {
      if (COMMENT.test(lines[i])) continue
      const starts = open === 1
      open += depth(lines[i])
      found.strings += strings(lines[i])
      if (!starts || /^\s*[\])}]/.test(lines[i])) continue
      found.entries++
      const ending = ENDING.exec(code(lines[i]))
      if (ending) found.sum += number(ending[1])
    }
    return found
  }
  const bare = code(first).replace(STRINGS, "")
  if (/[[{]/.test(bare)) return { strings: strings(first) }
  const found = NUMBER.exec(bare)
  return found ? { value: number(found[0]) } : null
}

// Each list a file marks: its name, line and measures.
function measure(path, text) {
  const lines = text.split("\n")
  const lists = []
  lines.forEach((line, at) => {
    const marker = MARKER.exec(line)
    if (!marker) return
    const [, name, wholeFile] = marker
    const found = measures(lines, at, wholeFile)
    if (!found) {
      throw new Error(`${path}:${at + 1}: list ${name} measures nothing`)
    }
    lists.push({ name, path, line: at + 1, measures: found })
  })
  return lists
}

// Every list at a revision, or in the working tree with none, by name.
function lists(rev) {
  const grep = ["grep", "-lE", String.raw`(//|\*|#)\s*list:\s*[a-z0-9]`]
  let files = ""
  try {
    files = git(
      ...grep,
      ...(rev ? [rev] : []),
      "--",
      "*.rs",
      "*.ts",
      "*.tsx",
      "*.js",
      "*.mjs",
      "*.txt"
    )
  } catch (error) {
    if (error.status !== 1) throw error // 1: no file has a marker
  }
  const found = new Map()
  for (const entry of files.split("\n").filter(Boolean)) {
    const path = rev ? entry.slice(rev.length + 1) : entry
    const text = rev
      ? git("show", `${rev}:${path}`)
      : readFileSync(path, "utf8")
    for (const list of measure(path, text)) {
      const other = found.get(list.name)
      if (other) {
        throw new Error(
          `${path}:${list.line}: list ${list.name} is marked at ${other.path}:${other.line} too`
        )
      }
      found.set(list.name, list)
    }
  }
  return found
}

const DATE = String.raw`\d{4}-\d{2}-\d{2}`
const DATED = new RegExp(String.raw`^Roma,? (${DATE})[,:] *\S`)
const ADR = new RegExp(String.raw`^ADR 0*(\d+), accepted by Roma (${DATE})\b`)
const COMMENT_LINK =
  /^https:\/\/github\.com\/0x1oceanlabs\/banda\/(?:issues|pull)\/\d+#issuecomment-\d+\b/

/** Why `word`, a List-Raise trailer's after its list's name, is no word of
 * Roma's; none when it is one. `index` gives docs/adr/README.md's text,
 * read only for an ADR. */
export function notRomas(word, index) {
  if (COMMENT_LINK.test(word)) return undefined
  const dated = DATED.exec(word)
  if (dated) return noDay(dated[1])
  const adr = ADR.exec(word)
  if (!adr) return "it is in none of the three forms"
  const n = adr[1].padStart(4, "0")
  const row = index()
    .split("\n")
    .find((line) => line.startsWith(`| [${n}]`))
  if (!row) return `ADR ${n} is not in docs/adr/README.md`
  // Its status is the row's third cell, not a note that quotes one.
  if (row.split("|")[3]?.trim() !== "**standing**")
    return `ADR ${n} is not standing`
  return noDay(adr[2])
}

/** Of a list's words, of every commit that names it, the one of Roma's;
 * or why none is, the last one's reason. */
export function wordOf(words, index) {
  let why
  for (const word of words) {
    why = notRomas(word, index)
    if (!why) return { word }
  }
  return { why }
}

const noDay = (day) => (dayOf(day) ? undefined : `${day} is no day`)

function main() {
  const args = process.argv.slice(2)
  const at = args.indexOf("--base")
  if (at >= 0 && !args[at + 1]) throw new Error("--base needs a revision")
  const rev = git(
    "rev-parse",
    "--verify",
    `${at >= 0 ? args[at + 1] : git("merge-base", "origin/main", "HEAD")}^{commit}`
  )

  // Each list's words, of every commit that names it.
  // Each list's words, of every commit that names it.
  const said = new Map()
  for (const value of (process.env.LIST_RAISE ?? "").split("\n")) {
    const [name, ...word] = value.split(",")
    const key = name.trim()
    if (key) said.set(key, [...(said.get(key) ?? []), word.join(",").trim()])
  }
  // The index as the base has it, a PR's own ADR no word yet; read once,
  // and only for a word that names an ADR.
  let read
  const index = () => (read ??= git("show", `${rev}:docs/adr/README.md`))

  const shown = (list) =>
    Object.entries(list.measures)
      .map(([what, n]) => (what === "value" ? `${n}` : `${n} ${what}`))
      .join(", ")
  let refused = 0
  function raised(list, what) {
    const words = said.get(list.name) ?? []
    const { word, why } = wordOf(words, index)
    if (words.length && why) {
      refused++
      console.log(
        `::error file=${list.path},line=${list.line}::List ${list.name} ${what}, but its List-Raise names no word of Roma's: ${why}. Say it as "Roma <YYYY-MM-DD>, <where>", "ADR <n>, accepted by Roma <YYYY-MM-DD>" or a link to the comment where he gave it (scripts/lists.mjs)`
      )
      return
    }
    if (word) {
      console.log(
        `::notice file=${list.path},line=${list.line}::List ${list.name} ${what}, by Roma's word: ${word}`
      )
      return
    }
    refused++
    console.log(
      `::error file=${list.path},line=${list.line}::List ${list.name} only falls, and ${what}. Take the other road (the registry, a fact, an intent, the kit), or, with Roma's word, say in a commit's trailer: List-Raise: ${list.name}, <where Roma said so>`
    )
  }

  const before = lists(rev)
  const after = lists(null)
  for (const [name, list] of after) {
    const was = before.get(name)
    const change = was && shown(was) !== shown(list) ? `${shown(was)} → ` : ""
    console.log(`${name}\t${change}${shown(list)}\t${list.path}:${list.line}`)
    const rose =
      was &&
      Object.entries(list.measures).some(
        ([what, n]) => n > (was.measures[what] ?? n)
      )
    if (rose) raised(list, `would rise from ${shown(was)} to ${shown(list)}`)
  }
  for (const [name, list] of before) {
    if (!after.has(name)) raised(list, "would lose its marker")
  }
  process.exit(refused ? 1 : 0)
}

if (import.meta.main) main()
