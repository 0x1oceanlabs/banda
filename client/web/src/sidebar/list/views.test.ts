import { expect, test } from "vitest"
import type { GroupBy } from "@banda/contract/sidebar"
import { menuOf } from "../../menu/menu"
import { layoutRows, viewsSource } from "./ViewMenu"

/** The rows the Banda menu shows for `words` in the sidebar's view. */
const views = (words: string, now: GroupBy = "none") =>
  menuOf({
    words,
    at: "root",
    inside: { kind: "inside", id: "views", source: viewsSource },
    sources: {
      lists: {},
      projects: [],
      actions: [],
      now: 0,
      items: () => [],
      found: [{ ...viewsSource, rows: layoutRows(now) }],
      weight: () => 0,
    },
  }).flatMap((group) =>
    group.rows.map((row) => {
      if (row.kind !== "found") throw new Error("not a source's row")
      return row.row.chosen ? `${row.row.title} ✓` : row.row.title
    })
  )

test("banda menu views still offers both sidebar layouts, with the current one ticked", () => {
  expect(views("")).toEqual(["Inbox ✓", "Projects"])
  expect(views("", "project")).toEqual(["Inbox", "Projects ✓"])
  // Found by its words, as the menu names it.
  expect(views("proj")).toEqual(["Projects"])
  for (const word of ["none", "inbox"]) expect(views(word)).toEqual(["Inbox ✓"])
  expect(views("group by")).toHaveLength(2)
})
