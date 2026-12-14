/**
 * Agent setup's sheet is one component for any Agent (#3369): every name,
 * maker and account it says comes from the Harness's record, through the
 * engine. This holds that its code names none of those the engine knows.
 * Comments may give one as an example; code may not.
 */
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "vitest"

const here = import.meta.dirname
const ui = join(here, "../../../../../client/ui/src")

/** The sheet, its words, and the agents pane's setup, tests aside. */
const files = [
  join(ui, "components/setup-sheet.tsx"),
  join(ui, "lib/setup.ts"),
  ...readdirSync(here)
    .filter((name) => /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name))
    .map((name) => join(here, name)),
]

/** The Harnesses, makers and accounts of the engine's kinds, and those
 * Banda has no kind for yet. */
const NAMES =
  /\b(?:Claude|Codex|Antigravity|Gemini|Grok|Anthropic|OpenAI|Google|ChatGPT|xAI)\b/

/** `source` without its comments, roughly: a `//` or `/*` inside a
 * string is taken for one too, which the setup's code does not write. */
const code = (source: string) =>
  source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1")

test("the setup sheet and its words name no Harness, maker or account", () => {
  const named = files.flatMap((file) =>
    code(readFileSync(file, "utf8"))
      .split("\n")
      .filter((line) => NAMES.test(line))
      .map((line) => `${file}: ${line.trim()}`)
  )
  expect(named).toEqual([])
  expect(files.length).toBeGreaterThan(3)
})
