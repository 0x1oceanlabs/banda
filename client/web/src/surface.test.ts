/**
 * A tile's surface is written once, `SURFACE` of `@banda/ui` (#4425; the
 * inventory's eighth item, #2742): the card, a Task's own window and the
 * old tile take it, and no other place writes its line again.
 */
import { join, relative } from "node:path"
import { code, drawingFiles } from "@banda/ui/testing/architecture"
import { expect, test } from "vitest"

const ROOT = join(__dirname, "../../..")
const OWNER = "client/ui/src/components/surface.tsx"

/** The surface's line, by its width: the one token only a tile takes. */
const LINE = "border-(length:--tile-border)"

// list: surface-own
const ALLOWED = [
  // The old window's tab, a tile of its own; it goes with that window.
  "client/web/src/tiling/Tabs.tsx",
]

test("a tile's surface is SURFACE, written once (#4425)", () => {
  const own = drawingFiles(ROOT)
    .filter((path) => /\.tsx?$/.test(path))
    .map((path) => relative(ROOT, path))
    .filter((path) => path !== OWNER && code(join(ROOT, path)).includes(LINE))
  expect(own.sort()).toEqual(ALLOWED)
  expect(code(join(ROOT, OWNER))).toContain(LINE)
})
