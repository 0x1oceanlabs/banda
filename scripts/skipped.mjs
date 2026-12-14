#!/usr/bin/env node
// No build or test reads the Markdown that `ci`'s `changes` step skips
// (#3344). A PR of that Markdown alone runs no check, so a file there that
// code reads would pass `ci` changed and break `main`.
//
// It walks the tracked code, comments aside, for a literal path to a
// Markdown file on a line that reads one: a reader (`include_str!`,
// `read_to_string`, `readFileSync`, …), an import, or a path anchored at
// `CARGO_MANIFEST_DIR`, `import.meta` or `__dirname`. It takes the path
// from the file's folder for what the compiler or bundler resolves, and
// from its package's folder and the top for what runs, and fails on one
// that DOCS skips and READ does not take back. A folder read whole, as
// `read_dir`, it does not see.
//
//   node scripts/skipped.mjs
import { execFileSync } from "node:child_process"
import { existsSync, readFileSync } from "node:fs"
import { dirname, join, normalize } from "node:path"

const CI = ".github/workflows/ci.yml"
/** ci.yml's line of what `changes` skips, which `skipped` mirrors:
 * Markdown at the top, and in docs/. */
const DOCS = `DOCS=(':(exclude,glob)*.md' ':(exclude,glob)docs/**/*.md')`
const ci = readFileSync(CI, "utf8")
/** What of those a test reads, which `changes` counts as code: its
 * `READ=(…)` line. */
const read = new Set(ci.match(/^\s*READ=\((.*)\)$/m)?.[1].split(/\s+/) ?? [])
const skipped = (path) =>
  (/^[^/]+\.md$/.test(path) || /^docs\/.+\.md$/.test(path)) && !read.has(path)

/** A line that reads a file by a path it names. */
const READS =
  /include_str!|include_bytes!|read_to_string|fs::read|readFileSync|readFile|CARGO_MANIFEST_DIR|import\.meta|__dirname|\bimport\b|require\(/
/** What the compiler or bundler resolves from the file's own folder. */
const RESOLVED =
  /include_str!|include_bytes!|\bimport\b|require\(|__dirname|import\.meta/
/** A literal path to Markdown, with a bundler's query or none. */
const PATH = /["'`]([^"'`\n$]+\.md)(\?[a-z]+)?["'`]/g
const COMMENT = /^\s*(\/\/|\/\*|\*|#)/
const CODE = /\.(rs|ts|tsx|mts|js|mjs|cjs)$/

/** The folder of the package `file` is of, where its tests run. */
const packageOf = (file) => {
  let folder = dirname(file)
  while (
    folder !== "." &&
    !existsSync(join(folder, "Cargo.toml")) &&
    !existsSync(join(folder, "package.json"))
  )
    folder = dirname(folder)
  return folder
}

const errors = []
// What it mirrors, as `changes` uses it.
const MIRRORED = [DOCS, `changes . "\${DOCS[@]}"`, `|| changes "\${READ[@]}"`]
if (!MIRRORED.every((line) => ci.includes(line)))
  errors.push(
    `::error file=${CI}::The \`changes\` step's DOCS is not \`${DOCS}\`, or \`code\` does not take READ back: scripts/skipped.mjs mirrors the two, so change them together.`
  )

const tracked = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" })
  .split("\0")
  .filter(Boolean)
const known = new Set(tracked)
for (const file of tracked.filter((path) => CODE.test(path))) {
  readFileSync(file, "utf8")
    .split("\n")
    .forEach((line, at) => {
      if (COMMENT.test(line) || !READS.test(line)) return
      const from = RESOLVED.test(line)
        ? [dirname(file)]
        : [packageOf(file), "."]
      for (const [, path] of line.matchAll(PATH)) {
        const found = from
          .map((folder) => normalize(join(folder, path)))
          .find((one) => known.has(one) && skipped(one))
        if (found)
          errors.push(
            `::error file=${file},line=${at + 1}::This reads ${found}, which ci.yml's \`changes\` step skips (DOCS): a PR of it alone would run no check. Add it to READ there, or read another file (#3344).`
          )
      }
    })
}
for (const error of errors) console.log(error)
process.exit(errors.length > 0 ? 1 : 0)
