#!/usr/bin/env node
// No build or test reads the Markdown that `ci`'s `changes` step skips
// (#3344). A PR of that Markdown alone runs no check, so a file there that
// code reads would pass `ci` changed and break `main`. This walks the
// tracked code for a read with a literal path (`include_str!`,
// `include_bytes!`, `read_to_string`, `fs::read`, `readFileSync`,
// `readFile`), taken from the reading file's folder and from the top, and
// fails on one that names a file the step skips.
//
//   node scripts/skipped.mjs
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { dirname, join, normalize } from "node:path"

/** The line of ci.yml's `changes` step that says what it skips, which
 * `skipped` mirrors: Markdown at the top, and in docs/. */
const DOCS = `DOCS=(':(exclude,glob)*.md' ':(exclude,glob)docs/**/*.md')`
const skipped = (path) =>
  /^[^/]+\.md$/.test(path) || /^docs\/.+\.md$/.test(path)

/** A read, and the first literal it is given, when it names Markdown. */
const READ =
  /(include_str!|include_bytes!|read_to_string|fs::read|readFileSync|readFile)\s*\([^"'`\n]*["'`]([^"'`\n$]+\.md)["'`]/g
const CODE = /\.(rs|ts|tsx|mts|js|mjs|cjs)$/

const errors = []
if (!readFileSync(".github/workflows/ci.yml", "utf8").includes(DOCS))
  errors.push(
    `::error file=.github/workflows/ci.yml::The \`changes\` step's DOCS is not \`${DOCS}\`, which scripts/skipped.mjs mirrors: change the two together.`
  )

const tracked = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" })
  .split("\0")
  .filter(Boolean)
const known = new Set(tracked)
for (const file of tracked.filter((path) => CODE.test(path))) {
  const lines = readFileSync(file, "utf8").split("\n")
  lines.forEach((line, at) => {
    for (const [, how, path] of line.matchAll(READ)) {
      const read = [join(dirname(file), path), path]
        .map((one) => normalize(one))
        .find((one) => known.has(one) && skipped(one))
      if (read)
        errors.push(
          `::error file=${file},line=${at + 1}::${how} reads ${read}, which ci.yml's \`changes\` step skips (DOCS): a PR of it alone would run no check. Read another file, or take it out of DOCS here and in scripts/skipped.mjs (#3344).`
        )
    }
  })
}
for (const error of errors) console.log(error)
process.exit(errors.length > 0 ? 1 : 0)
