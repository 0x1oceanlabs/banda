/**
 * The browser Pane's own border (#5158): a machine's tab is any client's,
 * a phone's as the desktop window's, and so are the Pane's shell and the
 * docked tab, with where it opens (#5374). They reach no value of the
 * Person's pages, which are Electron's: not `./pages`, the window's bridge
 * (`./host`, `./desktop`) or `electron`. A type is no value: an
 * `import type` names nothing at run time.
 */
import { readFileSync } from "node:fs"
import { basename, dirname, isAbsolute, join, relative } from "node:path"
import {
  beyond,
  valuesTaken,
  workspaceResolver,
} from "@banda/ui/testing/architecture"
import { expect, test } from "vitest"

const FOLDER = import.meta.dirname
/** The Pane's shell, the machine tab's own file and the docked tab, where
 * their reach is walked from. */
const SHELL = join(FOLDER, "Shell.tsx")
const DOCKED = join(FOLDER, "DockedTabs.tsx")
const MACHINE = join(FOLDER, "MachineTab.tsx")
/** What the machine's side may not reach. */
const ELECTRONS = new Set(["pages", "host", "desktop"])
const resolve = workspaceResolver(join(FOLDER, "../../../.."))

/** Files the machine's side reaches that still reach the Person's pages,
 * each with its reason: none, since #5160.
 * list: browser-machine-reach
 */
const CROSSING: [string, string][] = []

test("a machine's tab, docked too, and the shell reach no value of the Person's pages", () => {
  const seen = new Set<string>()
  /** Each file that reaches them, and what it reaches. */
  const crossing = new Map<string, string[]>()
  const walk = (file: string) => {
    if (seen.has(file)) return
    seen.add(file)
    const source = readFileSync(file, "utf8")
    for (const [module, names] of Object.entries(valuesTaken(source, file))) {
      // A module it takes nothing of but types loads nothing.
      if (names.length === 0) continue
      const near = isAbsolute(module)
      if (module === "electron" || (near && ELECTRONS.has(basename(module)))) {
        const at = relative(FOLDER, file)
        crossing.set(at, [...(crossing.get(at) ?? []), basename(module)])
        continue
      }
      const next = near && resolve(`./${relative(dirname(file), module)}`, file)
      if (next) walk(next)
    }
  }
  walk(SHELL)
  // It is handed the shown tab's body, and knows neither half.
  expect(seen).not.toContain(MACHINE)
  walk(MACHINE)
  walk(DOCKED)
  // The walk goes on past the first file.
  expect(seen).toContain(join(FOLDER, "threads.ts"))
  expect(seen).toContain(join(FOLDER, "holders.ts"))
  const found = [...crossing.keys()]
  const listed = CROSSING.map(([at]) => at)
  expect(
    beyond(found, listed).map((at) => `${at}: ${crossing.get(at)!.join(", ")}`)
  ).toEqual([])
  // A crossing gone leaves the list.
  expect(beyond(listed, found)).toEqual([])
})
