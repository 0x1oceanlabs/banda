import { readFileSync } from "node:fs"
import { dynamicIconImports } from "lucide-react/dynamic"
import { expect, test } from "vitest"
import {
  findIcons,
  groupsOf,
  iconNamed,
  loadIcons,
  moved,
  rowsOf,
  type IconLine,
} from "./icons"

const icons = await loadIcons()
const { version } = JSON.parse(
  readFileSync(
    `${import.meta.dirname}/../../node_modules/lucide-react/package.json`,
    "utf8"
  )
) as { version: string }

test("the icons are those of the lucide-react installed, each in a group (#4878)", () => {
  expect(icons.version, "run node scripts/lucide-icons.mjs").toBe(version)
  const names = icons.icons.map(([name]) => name)
  expect(names.filter((name) => !(name in dynamicIconImports))).toEqual([])
  const grouped = new Set(
    groupsOf(icons).flatMap((group) => group.icons.map(([name]) => name))
  )
  expect(names.filter((name) => !grouped.has(name))).toEqual([])
})

test("a word finds an icon by its name first, then by what Lucide says of it, and all words asked must answer", () => {
  const found = (query: string) => findIcons(icons, query).map(([name]) => name)
  expect(found("rocket")[0]).toBe("rocket")
  expect(found("boat")).toEqual(expect.arrayContaining(["ship", "sailboat"]))
  expect(found("Boat")).toEqual(found("boat"))
  expect(found("home")).toContain("house")
  expect(found("tree pine")).toEqual(["tree-pine"])
  expect(found("no such icon")).toEqual([])
})

test("an icon Lucide named anew is found by the name it had", () => {
  expect(iconNamed(icons, "music")?.[0]).toBe("eighth-notes")
  expect(findIcons(icons, "music")[0]?.[0]).toBe("eighth-notes")
  expect(iconNamed(icons, undefined)).toBeUndefined()
})

test("an icon asked for by its whole name, now or before, comes first", () => {
  const asked = icons.icons.flatMap(([name, , , was]) =>
    [name, ...was]
      .filter((one) => iconNamed(icons, one)?.[0] === name)
      .map((one) => ({ one, name }))
  )
  expect(asked.length).toBeGreaterThan(icons.icons.length)
  // Each search reads them all: every eighth one tells enough.
  const lost = [
    ...["check-check", "arrow-up-down", "check circle"].map((one) => ({
      one,
      name: iconNamed(icons, one.replace(" ", "-"))![0],
    })),
    ...asked.filter((_, at) => at % 8 === 0),
  ].filter(({ one, name }) => findIcons(icons, one)[0]?.[0] !== name)
  expect(lost).toEqual([])
})

const line = (name: string): IconLine => [name, [], [], [], []]
const rows = rowsOf(
  [
    { title: "One", icons: ["a", "b", "c"].map(line) },
    { title: "None", icons: [] },
    { title: "Two", icons: ["d", "e"].map(line) },
  ],
  2
)

test("each part is its title and its rows, and one with none is left out", () => {
  expect(
    rows.map((row) =>
      typeof row === "string" ? row : row.map(([name]) => name).join("")
    )
  ).toEqual(["One", "ab", "c", "Two", "de"])
})

test("the arrows go over the titles and stay in the list", () => {
  const first = { row: 1, column: 0 }
  expect(moved(rows, undefined, "ArrowDown")).toEqual(first)
  expect(moved(rows, first, "ArrowUp")).toEqual(first)
  expect(moved(rows, first, "ArrowLeft")).toEqual(first)
  expect(moved(rows, { row: 1, column: 1 }, "ArrowDown")).toEqual({
    row: 2,
    column: 0,
  })
  expect(moved(rows, { row: 2, column: 0 }, "ArrowRight")).toEqual({
    row: 4,
    column: 0,
  })
  expect(moved(rows, { row: 4, column: 0 }, "ArrowLeft")).toEqual({
    row: 2,
    column: 0,
  })
  expect(moved(rows, { row: 4, column: 1 }, "ArrowDown")).toEqual({
    row: 4,
    column: 1,
  })
  expect(moved([], undefined, "ArrowDown")).toBeUndefined()
  // From where the view stands, when none is in hand.
  expect(moved(rows, undefined, "ArrowDown", 3)).toEqual({ row: 4, column: 0 })
})
