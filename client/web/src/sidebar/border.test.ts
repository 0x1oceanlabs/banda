/**
 * The sidebar's border (ADR 0143, decision 4): a program in the page
 * with a folder of its own, that draws the rows its sources give it and
 * on a gesture runs an action by its id.
 *
 * - In: the rest of the page takes it only through `index.ts`, which
 *   `../architecture.test.ts` holds ("outside the sidebar, its code is
 *   taken only through its door"), with what the list takes as code and
 *   the ceiling on its frame.
 * - Out: what it takes of the rest of the page is the list here, by
 *   file. It only falls.
 * - Its rows come in by `sources.ts` alone.
 * - It names no App: the two types a Task's card still reads of an App's
 *   contract are listed, and that list only falls too.
 */
import { readFileSync } from "node:fs"
import { dirname, relative, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { expect, test } from "vitest"
import { sources } from "@banda/ui/testing/architecture"

const here = dirname(fileURLToPath(import.meta.url))
const page = resolve(here, "..")

/** Every module `file` names, by an import or an export from. */
const named = (file: string): string[] =>
  [
    ...readFileSync(file, "utf8").matchAll(
      /(?:from|import)\s*\(?\s*["']([^"']+)["']/g
    ),
  ].map((match) => match[1])

/** The sidebar's own code, its tests left out, each by its path in it. */
const files = sources(here, { tests: false }).map((file) => ({
  file,
  name: relative(here, file),
}))

/** What `name`s the files take: `of(file)` gives each its names. */
const taken = (of: (file: string) => string[]): Record<string, string[]> =>
  Object.fromEntries(
    files
      .map(({ file, name }) => [name, [...new Set(of(file))].sort()] as const)
      .filter(([, names]) => names.length > 0)
  )

/**
 * What each file of the sidebar takes of the rest of the page, by the
 * page's folder and file. It only falls: a new line is a new road out of
 * the sidebar, and takes another road first, as an action by its id, a
 * source (`sources.ts`), or `@banda/ui`.
 */
// list: sidebar-out
const OUT: Record<string, string[]> = {
  "bar/Counts.tsx": ["look"],
  "bar/SmallList.tsx": [
    "look",
    "tiling/kept",
    "tiling/opening",
    "titles/ThreadMenu",
  ],
  "cards/ProjectCard.tsx": ["trust/TrustCard", "trust/not-now"],
  "cards/ThreadCard.tsx": ["machines/words"],
  "list/CardMenu.tsx": ["titles/ThreadMenu"],
  "list/Edge.tsx": ["tiling/layout"],
  "list/Empty.tsx": ["window/items"],
  "list/Foot.tsx": ["calls/quiet"],
  "list/HostPart.tsx": ["bar/update/heard"],
  "list/LaterPicker.tsx": ["calls/later-time", "look", "window/items"],
  "list/MachineCard.tsx": ["calls/battery", "machines/words"],
  "list/MachinesPopover.tsx": [
    "bar/update/heard",
    "calls/battery",
    "machines/words",
  ],
  "list/PickList.tsx": ["trust/TrustCard"],
  "list/ProjectMenu.tsx": ["menu/menu", "titles/ThreadMenu", "trust/not-now"],
  "list/SectionView.tsx": ["window/items"],
  "list/Sidebar.tsx": ["look", "trust/TrustCard"],
  "list/ThreadRow.tsx": ["titles/Title"],
  "list/ViewMenu.tsx": ["boot", "look"],
  "list/useActs.ts": ["window/items"],
  "list/write-setting.ts": ["settings/write"],
  "model/inbox.ts": ["calls/later-time"],
  "model/undo.ts": ["window/items"],
  // The rows' sources. The Tiling's two came with the open Panes (ADR
  // 0143, decisions 3 and 4): a Pane's row is the Tiling's, and comes in
  // here as the Tasks' rows do.
  "sources.ts": [
    "calls/stores",
    "tiling/kept",
    "tiling/model",
    "trust/not-now",
  ],
}

test("the sidebar takes of the rest of the page only what its list holds", () => {
  const out = taken((file) =>
    named(file)
      .filter((name) => name.startsWith("."))
      .map((name) => relative(page, resolve(dirname(file), name)))
      .filter((path) => !path.startsWith("sidebar"))
  )
  expect(out).toEqual(OUT)
})

test("the sidebar's rows come in by its sources alone", () => {
  // What every module lists and the Later clock that reads it: the
  // Window's stores of what calls.
  const readers = Object.entries(OUT)
    .filter(([, names]) => names.includes("calls/stores"))
    .map(([name]) => name)
  expect(readers).toEqual(["sources.ts"])
})

/** The contract's parts that are no App's: the kernel's and the
 * platform's, which every part of the page may read. */
const PLATFORM = new Set(["look", "machines", "settings", "sidebar"])

/** The Apps' types the sidebar still reads, by file: a Task's card draws
 * what its Agent does and its pull request by them. It only falls. */
// list: sidebar-apps
const APPS: Record<string, string[]> = {
  "cards/model.ts": ["agents", "pulls"],
}

test("the sidebar names no App", () => {
  const apps = taken((file) =>
    named(file)
      .map((name) => /^@banda\/contract\/([\w-]+)/.exec(name)?.[1])
      .filter((part): part is string => !!part && !PLATFORM.has(part))
  )
  expect(apps).toEqual(APPS)
  // Nor an App's package, nor a kind of Pane by its name.
  for (const { file, name } of files) {
    const text = readFileSync(file, "utf8")
    expect(text, name).not.toMatch(/@banda\/[\w-]+-pane/)
    expect(text, name).not.toMatch(
      /["'](?:agents|terminal|browser|files)\.\w+["']/
    )
  }
})
