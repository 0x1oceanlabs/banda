/**
 * A tile's surface is written once, `SURFACE` of `@banda/ui` (#4425; the
 * inventory's eighth item, #2742): the card, a Task's own window and the
 * old tile take it, and no other place writes its line again.
 */
import { join, relative } from "node:path"
import { code, drawingFiles } from "@banda/ui/testing/architecture"
import { READS_EVERY_FILE } from "@banda/ui/testing/reads-every-file"
import { expect, test, vi } from "vitest"

vi.setConfig({ testTimeout: READS_EVERY_FILE })

const ROOT = join(__dirname, "../../..")
const OWNER = "client/ui/src/components/surface.tsx"

/** The surface, by its line's width, the one token only a tile takes,
 * or by a tile's corner and shadow in one class string. */
const LINE = "border-(length:--tile-border)"
const OWN = /["'`][^"'`]*\brounded-tile\b[^"'`]*\bshadow-tile\b[^"'`]*["'`]/
const writes = (source: string) => source.includes(LINE) || OWN.test(source)

// list: surface-own
const ALLOWED = [
  // The door's card, alone on its page with a plain line: the door's.
  "client/web/src/door/DoorCard.tsx",
  // The old window's tab, a tile of its own; it goes with that window.
  "client/web/src/tiling/Tabs.tsx",
]

test("a tile's surface is SURFACE, written once (#4425)", () => {
  const own = drawingFiles(ROOT)
    .filter((path) => /\.tsx?$/.test(path))
    .map((path) => relative(ROOT, path))
    .filter((path) => path !== OWNER && writes(code(join(ROOT, path))))
  expect(own.sort()).toEqual(ALLOWED)
  expect(writes(code(join(ROOT, OWNER)))).toBe(true)
  expect(writes('"m-2 rounded-tile border bg-tile shadow-tile"')).toBe(true)
  expect(writes('"rounded-tile border bg-tile p-3"')).toBe(false)
})
