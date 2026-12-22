/**
 * The browser Pane's own border (#5158): a machine's tab is any client's,
 * a phone's as the desktop window's, so what draws one reaches no value of
 * the Person's pages, which are Electron's: not `./pages`, the window's
 * bridge (`./host`, `./desktop`) or `electron`. A type is no value: an
 * `import type` names nothing at run time.
 */
import { existsSync, readFileSync } from "node:fs"
import { basename, dirname, join, relative } from "node:path"
import { expect, test } from "vitest"

const FOLDER = import.meta.dirname
/** The machine tab's own file, where its reach is walked from. */
const START = join(FOLDER, "MachineTab.tsx")
/** What the machine's side may not reach. */
const ELECTRONS = new Set(["pages", "host", "desktop"])

/** The modules `source` loads at run time: every import and re-export
 * but `import type` and `export type`. */
function valueImports(source: string): string[] {
  return [
    ...source.matchAll(
      /^(?:import|export)\s+(?!type\b)(?:[^"';]*?\bfrom\s*)?["']([^"']+)["']/gm
    ),
  ].map((match) => match[1]!)
}

/** The file a relative `name` of `from` is. */
function fileOf(from: string, name: string): string | undefined {
  const base = join(dirname(from), name)
  return [`${base}.ts`, `${base}.tsx`, join(base, "index.ts")].find(existsSync)
}

/** Files the machine's side reaches that still reach the Person's pages,
 * each with its reason, which go with #5160.
 * list: browser-machine-reach
 */
const CROSSING: [string, string][] = [
  // A Thread's title and turn, beside the lends and waits of the Person's
  // pages, which follow the same lists.
  ["threads.ts", "#5160"],
  // A page's icon, beside the tabs' row, which reads the Person's pages.
  ["TabsInView.tsx", "#5160"],
]
const ALLOWED = new Set(CROSSING.map(([at]) => at))

test("a machine's tab reaches no value of the Person's pages", () => {
  const seen = new Set<string>()
  const crossing: string[] = []
  const listed = new Set<string>()
  const walk = (file: string) => {
    if (seen.has(file)) return
    seen.add(file)
    const at = relative(FOLDER, file)
    for (const name of valueImports(readFileSync(file, "utf8"))) {
      const electron =
        name === "electron" ||
        (name.startsWith(".") && ELECTRONS.has(basename(name)))
      if (electron) {
        if (ALLOWED.has(at)) listed.add(at)
        else crossing.push(`${at}: ${name}`)
        continue
      }
      if (!name.startsWith(".")) continue
      const next = fileOf(file, name)
      if (next) walk(next)
    }
  }
  walk(START)
  expect(crossing).toEqual([])
  // A crossing gone leaves the list.
  expect([...ALLOWED].filter((at) => !listed.has(at))).toEqual([])
})
