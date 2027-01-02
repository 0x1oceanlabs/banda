// @vitest-environment happy-dom
/**
 * The settings among what the Banda menu finds, beside the Window's own
 * actions (#5863, slice 4): what Enter takes for a word, from where the
 * focus was. With the real actions and sections, and the menu's ranking.
 */
import { act } from "react"
import { createRoot } from "react-dom/client"
import type { FindProps, MenuRow } from "@banda/ui/module"
import { beforeAll, expect, test, vi } from "vitest"
import { actionRows } from "../actions/source"
import { type Found, menuOf, RESULTS } from "../menu/menu"
import { chosenAt, FIRST } from "../menu/rank"
import { ACTIONS } from "../window/actions"
import { modules } from "../modules"
import { LINES, TRUST } from "./names"
import { NAV, parseLink, SECTIONS } from "./sections"
import { settingsSource } from "./source"

vi.mock("../titles/ThreadMenu", async (real) => ({
  ...(await real<typeof import("../titles/ThreadMenu")>()),
  useEveryProject: () => [{ id: "p1" }],
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let settings: readonly MenuRow[] = []
beforeAll(async () => {
  const { Find } = settingsSource
  const at = { entered: false, project: "p1" } as FindProps["at"]
  const root = createRoot(document.createElement("div"))
  await act(async () =>
    root.render(
      <Find words="x" at={at} found={(rows) => void (settings = rows)} />
    )
  )
})

const ask: Found = {
  id: "ask",
  label: "",
  rows: [{ id: "ask", title: "New Task with these words", run: () => {} }],
}
const tasks = (...titles: string[]): Found => ({
  id: "tasks",
  label: "Tasks",
  kind: "Task",
  sift: 20,
  rows: titles.map((title) => ({ id: title, title, run: () => {} })),
})

/** The menu's rows for `words`, the focus having been in `scopes`. */
function at(
  words: string,
  scopes: string[] = [],
  {
    more = [],
    used = {},
  }: { more?: Found[]; used?: Record<string, number> } = {}
) {
  const found: Found[] = [
    ...more,
    {
      id: "window.actions",
      label: "Actions",
      kind: "Action",
      sift: 8,
      rows: actionRows(
        { actions: ACTIONS, binds: [], scopes },
        undefined,
        true
      ),
    },
    { ...settingsSource, rows: settings },
    ask,
  ]
  const groups = menuOf({
    words,
    sources: { found, weight: (id) => used[id] ?? 0 },
  })
  const rows = groups.flatMap((group) => group.rows)
  const taken = rows[chosenAt(rows, FIRST)]
  return {
    enter: taken?.id,
    ids: rows.map(({ id }) => id),
    results: groups.find(({ label }) => label === RESULTS)?.rows ?? [],
  }
}

const TASK = ["composer", "task"]
const PLACES_OF_FOCUS = [
  [],
  TASK,
  ["browser"],
  ["files"],
  ["terminal"],
  ["sidebar"],
]

test("every section, line and place is found by the name its page has, and its link opens it", () => {
  const titles = new Set(settings.map(({ title }) => title))
  for (const { title } of SECTIONS) expect(titles).toContain(title)
  for (const { title } of NAV.flatMap(({ entries }) => entries))
    expect(titles).toContain(title)
  for (const row of settings) {
    const run = vi.fn()
    row.run?.({ run } as never)
    const [action, { link }] = run.mock.calls[0] as [string, { link: string }]
    expect(action).toBe("settings.open")
    expect(SECTIONS.map(({ id }) => id)).toContain(link.split("/")[0])
  }
  expect(parseLink(`projects/${TRUST.key("p1")}`).key).toBe("p1.trust")
  expect(LINES.layout.ids).toEqual(["sidebar"])
  expect(new Set(settings.map(({ id }) => id)).size).toBe(settings.length)
})

test("a section's name takes Enter to it, from wherever the focus was, and no action by its hidden id", () => {
  for (const scopes of PLACES_OF_FOCUS)
    for (const [word, link] of [
      ["agents", "agents"],
      ["agent", "agents"],
      ["keys", "keys"],
      ["sidebar", "sidebar"],
      ["sharing", "sharing"],
      ["machines", "machines"],
      ["layout", "line.layout"],
      ["invite", "machines/members.invite"],
      ["trust", "trust"],
    ])
      expect([word, at(word, scopes).enter]).toEqual([word, `settings.${link}`])
  expect(
    at("agents", TASK).ids.filter((id) => id.startsWith("action:"))
  ).toEqual([])
})

test("the thing itself comes before the settings of it", () => {
  const usual = (word: string) => at(word).enter
  expect(usual("browser")).toBe("action:browser.new")
  expect(usual("terminal")).toBe("action:terminal.new")
  expect(usual("files")).toBe("action:files.tree")
  expect(usual("settings")).toBe("action:settings.open")
  expect(usual("git")).toBe("action:git.diff")
  expect(at("agents", [], { more: [tasks("Agents review")] }).enter).toBe(
    "Agents review"
  )
})

test("what has nowhere to run is no row, and Enter gives its words to no Agent", () => {
  for (const word of ["next tab", "send", "account", "wait", "stop waiting"]) {
    const { enter, results, ids } = at(word, TASK)
    expect([word, enter, results.length]).toEqual([word, undefined, 0])
    expect(ids).toContain("ask")
  }
  expect(at("fix the machines page", TASK).enter).toBe("ask")
  const own = ACTIONS.filter(({ scope, unlisted }) => scope && !unlisted)
  expect(own.length).toBeGreaterThan(50)
  for (const { id, title, scope, sheetOnly, outside } of own) {
    if (outside) continue
    expect(at(title).ids, id).not.toContain(`action:${id}`)
    const there = expect(at(title, [scope!]).ids, id)
    if (sheetOnly) there.not.toContain(`action:${id}`)
    else there.toContain(`action:${id}`)
  }
})

test("an action found by its id alone shows, and waits to be chosen", () => {
  for (const word of ["tree", "reset"]) {
    const { enter, results } = at(word)
    expect([word, enter]).toEqual([word, undefined])
    expect(results.length).toBeGreaterThan(0)
  }
})

test("the search of the settings is offered from anywhere", () => {
  for (const scopes of PLACES_OF_FOCUS)
    expect(at("search the settings", scopes).enter).toBe(
      "action:settings.search"
    )
})

test("the sections are the Apps' own, as each declares it", () => {
  for (const { settings: own } of modules)
    if (own)
      expect(settings.map(({ id }) => id)).toContain(`settings.${own.id}`)
})
