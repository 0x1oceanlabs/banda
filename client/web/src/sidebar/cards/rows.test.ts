/**
 * The list's rows are one row (#4325; the inventory's first item, #4085):
 * a Task's card, a Pane's row, an Arc's line and a New line take their
 * hover and their height from `row.tsx`. Here no row of the list draws a
 * hover fill by hand, `hover:bg-…` or `group-hover/…:bg-…`, nor stands
 * 28 or 30 px high, `min-h-7` or `min-h-7.5`, where the design's row is
 * 32 (#5716).
 */
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "vitest"

const SRC = join(__dirname, "../..")

/** The files that draw the list's rows. The Bar's widgets, `sidebar/bar`,
 * draw a popover's lines, the popovers' item (#4085, 3). */
const ROWS = [
  ...["sidebar/list", "sidebar/cards"].flatMap((folder) =>
    readdirSync(join(SRC, folder))
      .filter((file) => /\.tsx?$/.test(file) && !file.includes(".test."))
      .map((file) => join(folder, file))
  ),
  "next/Side.tsx",
]

/** A hover fill or a height of their own. */
const OWN =
  /(?:^|[\s"'`:])(?:group-)?hover(?:\/[\w-]+)?:bg-|\bmin-h-7(?:\.5)?(?![\w.])/

// list: rows-own-look
const ALLOWED: string[] = []

test("no row of the list draws its hover or its height but as the one row does (#4325)", () => {
  const own = ROWS.filter((file) =>
    OWN.test(readFileSync(join(SRC, file), "utf8"))
  )
  expect(own.sort()).toEqual(ALLOWED)
})
