import { readdirSync } from "node:fs"
import { rowsOf, SCHEMAS } from "@banda/contract/settings"
import { expect, test } from "vitest"
import { modules } from "../modules"
import { shownLookWords } from "./Appearance"
import {
  appearanceFor,
  entryOf,
  groupsOf,
  inNext,
  NAV_NEXT,
  ownFile,
  parseLink,
  restOf,
  search,
  SECTIONS,
  switches,
} from "./sections"

test("the file has three ways to show another machine on its rows, two of which the Show card's switch is (#4821)", () => {
  const row = rowsOf("sidebar.toml").find((one) => one.key === "machines.rows")
  expect(row?.control).toMatchObject({
    kind: "choice",
    options: [
      { value: "named", title: "Icon and name" },
      { value: "icon", title: "Icon" },
      { value: "off", title: "Off" },
    ],
  })
})

test("each section has an id of its own, so a link can open any of them", () => {
  const ids = SECTIONS.map((section) => section.id)
  expect(ids).toEqual([...new Set(ids)])
  for (const section of SECTIONS) {
    expect(parseLink(section.id).section).toBe(section)
    expect(parseLink(`${section.id}/some.key`)).toEqual({
      section,
      key: "some.key",
    })
  }
})

test("the Files App's section keeps the link files, and the settings files have their own", () => {
  expect(parseLink("files").section.title).toBe("Files")
  expect(parseLink("settings-files").section.title).toBe("Settings files")
})

test("an App's section is the one its module declares, and the Apps' stand in the modules' order between the Window's own (the window's rule 4)", () => {
  const declared = modules.flatMap((module) => module.settings ?? [])
  expect(declared.map((section) => section.id)).toEqual([
    "agents",
    "terminal",
    "browser",
    "files",
    "apps",
  ])
  // An App's section goes by the App's id.
  for (const module of modules)
    if (module.settings) expect(module.settings.id).toBe(module.id)
  const at = (id: string) => SECTIONS.findIndex((s) => s.id === id)
  expect(SECTIONS.slice(at("sounds") + 1, at("keys"))).toEqual(declared)
})

const sectionOf = (id: string) => SECTIONS.find((s) => s.id === id)!
const keysOf = (id: string) =>
  groupsOf(sectionOf(id)).flatMap((g) => g.rows.map((r) => r.key))

test("sidebar.toml's two machine keys show only in Machines, not in Sidebar, while Sidebar keeps its others", () => {
  expect(keysOf("sidebar")).not.toContain("machines.rows")
  expect(keysOf("sidebar")).not.toContain("machines.this-too")
  expect(keysOf("sidebar")).toContain("group")
  // Drawn by the Machines section's Show card, not as rows of its own.
  expect(keysOf("machines")).toEqual([])
  expect(sectionOf("machines").files?.at(-1)).toMatchObject({
    name: "sidebar.toml",
    tables: ["machines"],
    drawn: true,
  })
})

test("a search finds the two machine keys, in the card's words, and lands on Machines", () => {
  const first = search("another machine's icon")[0]
  expect(first).toMatchObject({
    section: { id: "machines" },
    row: { key: "machines.rows", title: "Another machine's icon on its Tasks" },
  })
  expect(parseLink(`${first.section.id}/${first.row.key}`)).toMatchObject({
    section: { id: "machines" },
    key: "machines.rows",
  })
  expect(search("show this machine")[0]).toMatchObject({
    section: { id: "machines" },
    row: { key: "machines.this-too", title: "Show this machine too" },
  })
  expect(search("machines.this-too")).toHaveLength(1)
})

test("with one machine, a search finds neither key, as the section draws neither", () => {
  expect(search("another machine's icon", false)).toEqual([])
  expect(search("show this machine", false)).toEqual([])
  // Other rows are found as before.
  expect(search("inbox.order", false).map((f) => f.row.key)).toContain(
    "inbox.order"
  )
})

test("the Tiling has a section of its own: the Flow, the widths and the rules (ADR 0127, decision 4)", () => {
  const groups = groupsOf(sectionOf("tiling"))
  expect(
    groups.map((group) => [group.title, group.rows.map((row) => row.title)])
  ).toEqual([
    ["", ["Flow"]],
    ["Widths", ["New column", "A column alone", "A column shows"]],
  ])
  expect(groups.flatMap((group) => group.rows.map((row) => row.file))).toEqual(
    Array(4).fill("tiling.toml")
  )
  // The steps are the file's, the search's and an Agent's (ADR 0149).
  expect(restOf(sectionOf("tiling")).map((row) => row.title)).toEqual([
    "Steps",
    "Heights",
  ])
  // The Flow left Agents, and the widths left Appearance, where what is
  // the screen's stays.
  expect(keysOf("agents")).not.toContain("flow")
  expect(
    restOf(sectionOf("appearance"))
      .map((row) => row.key)
      .filter((key) => /^columns\b/.test(key))
  ).toEqual(["columns.center", "columns.min", "columns.snap"])
})

test("a search finds the Flow, the widths, the steps and the rules in the Tiling's section, and a link opens each", () => {
  for (const [words, key] of [
    ["flow", "flow"],
    ["width", "columns.presets"],
    ["steps", "columns.presets"],
    ["new column", "columns.default"],
    ["rules", "rule"],
  ]) {
    const found = search(words!).filter((one) => one.section.id === "tiling")
    expect(found.map((one) => one.row.key)).toContain(key)
    expect(parseLink(`tiling/${key}`)).toEqual({
      section: sectionOf("tiling"),
      key,
    })
  }
})

test("the new window lists no Tiling, and a search lands on what of it the new window reads, the Agent's steps, the tiles' heights and the rules; the old window's list is as it was (#2742, walk 7)", () => {
  const titles = (list: typeof NAV_NEXT) =>
    list.flatMap((group) =>
      group.entries.map((entry) => [
        entry.title,
        entry.sections.map((one) => one.id),
      ])
    )
  expect(titles(NAV_NEXT)).toContainEqual(["Layout", ["sidebar"]])
  expect(titles(NAV_NEXT).flatMap(([, ids]) => ids)).not.toContain("tiling")
  expect(entryOf(sectionOf("tiling")).sections.map((one) => one.id)).toEqual([
    "tiling",
    "sidebar",
  ])
  const tiling = inNext(sectionOf("tiling"))
  expect(entryOf(tiling, true).title).toBe("Layout")
  expect(groupsOf(tiling)).toEqual([])
  expect(restOf(tiling).map((row) => row.key)).toEqual([
    "columns.presets",
    "columns.heights",
  ])
  expect(tiling.Foot).toBe(sectionOf("tiling").Foot)
  const there = (words: string) =>
    search(words, true, true)
      .filter((one) => one.section.id === "tiling")
      .map((one) => one.row.key)
  expect(there("steps")).toEqual(["columns.presets", "columns.heights"])
  expect(there("heights")).toEqual(["columns.heights"])
  expect(there("rules")).toEqual(["rule"])
  for (const words of ["flow", "column alone"])
    expect(there(words), words).toEqual([])
  // A link to what it does not draw shows the whole section.
  expect(inNext(sectionOf("tiling"), "flow")).toBe(sectionOf("tiling"))
  expect(inNext(sectionOf("tiling"), "columns.presets")).toBe(tiling)
  expect(inNext(sectionOf("tiling"), "columns.heights")).toBe(tiling)
  // Every other section is the same in both.
  expect(inNext(sectionOf("appearance"))).toBe(sectionOf("appearance"))
})

test("the new window's Sidebar draws its view menu and origin switch, and a link to another shows the whole section (#4241)", () => {
  const sidebar = inNext(sectionOf("sidebar"))
  expect(sidebar).not.toBe(sectionOf("sidebar"))
  expect(
    groupsOf(sidebar).flatMap((group) => group.rows.map((row) => row.key))
  ).toEqual(["group", "card", "inbox.order", "arcs.tasks", "projects.origin"])
  expect(sidebar.custom?.card).toBeDefined()
  const there = (words: string) =>
    search(words, true, true)
      .filter((one) => one.section.id === "sidebar")
      .map((one) => one.row.key)
  expect(there("card")).toContain("card")
  // What it does not draw, the search still finds, but what its list
  // reads not.
  expect(restOf(sidebar).map((row) => row.key)).toContain("later.presets")
  expect(there("later.presets")).toEqual(["later.presets"])
  for (const key of ["sort.by", "projects.order"])
    expect(there(key), key).not.toContain(key)
  expect(inNext(sectionOf("sidebar"), "card")).toBe(sidebar)
  expect(inNext(sectionOf("sidebar"), "sort.by")).toBe(sectionOf("sidebar"))
})

test("a key another table draws is found too, and leads to the section that draws it (ADR 0149, decision 2)", () => {
  const drawn = rowsOf("agents.toml").filter(({ key }) => /^start\b/.test(key))
  expect(drawn.length).toBeGreaterThan(0)
  for (const { key } of drawn)
    expect(
      search(key)
        .filter((found) => found.row.key === key)
        .map((found) => found.section.id)
    ).toEqual(["agents"])
})

test("a section switches with Settings for where it shows one machine's part: a file's, or what its engine keeps; Machines shows every machine itself", () => {
  const switching = SECTIONS.filter(switches).map((section) => section.id)
  // What an engine keeps, in no file.
  expect(switching).toEqual(
    expect.arrayContaining(["general", "projects", "problems"])
  )
  // A file with a part of the machine's.
  expect(switching).toEqual(expect.arrayContaining(["agents", "sharing"]))
  // This device's alone, and every machine's.
  expect(switching).not.toContain("appearance")
  expect(switching).not.toContain("machines")
})

test("Appearance draws the theme, the mode, the glass, the corners and the accent itself, once, and a search finds each (ADR 0100, decision 6)", () => {
  const keys = keysOf("appearance")
  for (const key of ["theme", "mode", "desk.glass", "shape.roundness"])
    expect(keys).not.toContain(key)
  expect(keys.filter((key) => key.startsWith("colors"))).toEqual([])
  // The old radius is read from a file still, and drawn no more.
  expect(keys).not.toContain("radius")
  expect(rowsOf("look.toml").map((row) => row.key)).toContain("radius")
  // Of the rest of look.toml, it draws the keys marked a Person's; the
  // others are no rows, and the search finds them (ADR 0149).
  expect(keys).toEqual(["font.size"])
  const rest = restOf(sectionOf("appearance")).map((row) => row.key)
  expect(rest).toEqual(
    expect.arrayContaining(["tile.border", "gaps.inner", "shape.window"])
  )
  for (const key of ["theme", "mode", "desk.glass", "radius", "font.size"])
    expect(rest).not.toContain(key)
  const found = (words: string) =>
    search(words)
      .filter(({ section }) => section.id === "appearance")
      .map(({ row }) => row.key)
  expect(found("accent")).toContain("colors.accent")
  // The old radius too, till its grace ends (ADR 0069).
  expect(found("corners")).toContain("shape.roundness")
  expect(found("glass")).toContain("desk.glass")
})

test("in a device with no pick of a theme, a browser tab or the phone, Appearance names no file: no row, no search result, no file to open, only its Body (ADR 0146, decision 4; #2111)", () => {
  const shown = appearanceFor(false)
  expect(shown.files).toBeUndefined()
  expect(shown.Body).toBeDefined()
  expect(groupsOf(shown)).toEqual([])
  expect(restOf(shown)).toEqual([])
  expect(ownFile(shown)).toBeUndefined()
  expect(switches(shown)).toBe(false)
  // The desktop's, which the list has outside a window, is as it was.
  const own = appearanceFor(true)
  expect(own).toEqual(sectionOf("appearance"))
  expect(ownFile(own)).toBe("look.toml")
  expect(own.Body).not.toBe(shown.Body)
})

test("a device with no pick says whose look it shows by the machine's name, and without a machine's name until its engine said it", () => {
  expect(shownLookWords("arc")).toBe(
    "This device shows arc's look. Change the theme in Banda's window on arc."
  )
  expect(shownLookWords()).toBe(
    "This device shows its machine's look. Change the theme in Banda's window there."
  )
})

test("a section draws only the keys marked for a Person: a key a file gains stays in the file, and the search finds it (ADR 0149, decision 1)", () => {
  for (const section of SECTIONS) {
    for (const group of groupsOf(section))
      for (const row of group.rows)
        expect(row.person, `${section.id}: ${row.key}`).toBe(true)
    for (const row of restOf(section))
      expect(row.person, `${section.id}: ${row.key}`).toBe(false)
  }
})

test("every settings file Banda has a schema of is read by the settings: keys.toml alone draws lines, not rows", () => {
  const folder = new URL(
    "../../../../sdk/contract/src/generated/schema/",
    import.meta.url
  )
  const files = readdirSync(folder)
    .map((name) => name.replace(/\.schema\.json$/, ".toml"))
    .sort()
  expect(files).toEqual([...Object.keys(SCHEMAS), "keys.toml"].sort())
})

test("every key of every settings file is reached: drawn as a row, or found by a search (ADR 0149)", () => {
  const lost = Object.keys(SCHEMAS).flatMap((file) =>
    rowsOf(file)
      .filter(
        ({ key }) =>
          !search(key, true).some(
            ({ row }) => row.key === key && row.file === file
          )
      )
      .map(({ key }) => `${file} ${key}`)
  )
  expect(lost).toEqual([])
})

test("a key a section names is a key of its files, drawn by one section alone", () => {
  const drawer = new Map<string, string>()
  for (const section of SECTIONS) {
    // Each key of the section's files, by the file it is in.
    const files = new Map(
      (section.files ?? [])
        .filter(({ name }) => name in SCHEMAS)
        .flatMap(({ name }) => rowsOf(name).map(({ key }) => [key, name]))
    )
    const named = [
      ...Object.keys(section.custom ?? {}),
      ...(section.files ?? []).flatMap((file) =>
        file.drawn === true ? [] : (file.drawn ?? [])
      ),
    ]
    for (const key of named) {
      expect([...files.keys()], `${section.id} names ${key}`).toContain(key)
      const at = `${files.get(key)} ${key}`
      expect(drawer.get(at) ?? section.id, at).toBe(section.id)
      drawer.set(at, section.id)
    }
  }
})

test("an Agent's CLI or model name finds setup in Agents", () => {
  for (const word of ["Gemini", "agy", "Antigravity", "Grok"]) {
    expect(search(word)[0]).toMatchObject({
      section: { id: "agents" },
      row: { key: "harness" },
    })
  }
})

test("a file's name finds all it holds, though no row says it (#4872)", () => {
  const found = search("Tiling.toml ", true, true).map(({ row }) => row)
  expect(found.map((row) => row.key)).toContain("rule")
  expect(new Set(found.map((row) => row.file))).toEqual(
    new Set(["tiling.toml"])
  )
})
