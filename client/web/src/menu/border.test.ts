/**
 * The Banda menu's border (ADR 0022, decision 4; #5863): one module with
 * one door, that draws the rows its sources give it and knows none of them
 * by name.
 *
 * - In: the rest of the page takes it only through `index.ts`, but for
 *   what `PAST` lists.
 * - Out: what it takes of the rest of the page is `OUT`, by file.
 * - That a module nobody wrote it for works whole is `inside.test.tsx`.
 *
 * Both lists only fall.
 */
import { readFileSync } from "node:fs"
import { dirname, relative, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { expect, test } from "vitest"
import { imports, sources } from "@banda/ui/testing/architecture"

const here = dirname(fileURLToPath(import.meta.url))
const page = resolve(here, "..")

/** The page's files `file` imports, by their folder and file. */
const named = (file: string): string[] =>
  imports(readFileSync(file, "utf8"))
    .filter((name) => name.startsWith("."))
    .map((name) => relative(page, resolve(dirname(file), name)))

/** What each of `files` takes that `taken` is true of. */
const takes = (files: string[], taken: (path: string) => boolean) =>
  Object.fromEntries(
    files
      .map((file) => {
        const names = [...new Set(named(file).filter(taken))].sort()
        return [relative(page, file), names] as const
      })
      .filter(([, names]) => names.length > 0)
  )

/** Who still reaches past the door: Settings, whose files #5862 holds, and
 * the theme, whose `menu/theme.ts` moves beside its source once Settings
 * may take it there. */
// list: menu-past-the-door
const PAST: Record<string, string[]> = {
  "settings/Appearance.tsx": ["menu/theme"],
  "settings/ProjectsSettings.tsx": ["menu/menu"],
  "theme/source.tsx": ["menu/theme"],
}

test("outside the menu, its code is taken only through its door", () => {
  const outside = sources(page, { tests: false }).filter(
    (file) => !relative(page, file).startsWith("menu/")
  )
  expect(takes(outside, (path) => path.startsWith("menu/"))).toEqual(PAST)
  // And the door only hands on: it holds no code of its own.
  const door = readFileSync(resolve(here, "index.ts"), "utf8")
  expect(
    door
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .replace(/export \{[^}]*\} from "\.\/[\w-]+"/g, "")
      .trim()
  ).toBe("")
})

/** What each file of the menu takes of the rest of the page. A new line is
 * a new road out of it, and takes another road first: a source, which its
 * owner declares. */
// list: menu-out
const OUT: Record<string, string[]> = {
  "menu/BandaMenu.tsx": [
    "actions/actions",
    "calls/stores",
    "machines/words",
    "registry",
    "trust/TrustCard",
    "trust/trust",
    "window/actions",
    "window/items",
    "window/top/use-top",
  ],
  "menu/add.ts": ["settings/whose", "trust/trust"],
  "menu/browse.ts": ["boot"],
  "menu/menu.ts": ["window/actions", "window/items"],
  "menu/restore.ts": ["devices/seal"],
  "menu/rows.tsx": [
    "actions/actions",
    "trust/TrustCard",
    "trust/trust",
    "window/actions",
  ],
  "menu/theme.ts": ["settings/write"],
}

test("the menu takes of the rest of the page only what its list holds", () => {
  const files = sources(here, { tests: false })
  expect(takes(files, (path) => !path.startsWith("menu"))).toEqual(OUT)
})
