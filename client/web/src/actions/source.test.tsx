/** The actions as the Banda menu's source says them. */
import type { Action, MenuRow } from "@banda/ui/module"
import { beforeEach, expect, test, vi } from "vitest"
import "../registry"
import type { Shell } from "../window/actions"
import type { InForce } from "./in-force"
import { ranked } from "../menu/rank"
import { actionRows, sheetRows } from "./source"

const set = vi.hoisted(() => vi.fn())
vi.mock("../settings/write", async (real) => ({
  ...(await real<typeof import("../settings/write")>()),
  onThisDevice: { set },
}))
beforeEach(() => set.mockReset().mockResolvedValue([]))

const action = (id: string, more: Partial<Action<Shell>> = {}) =>
  ({ id, title: id, section: "Banda", run: () => {}, ...more }) as Action<Shell>
const force = (...actions: Action<Shell>[]): InForce => ({ actions, binds: [] })
const actsOf = ({ acts = [] }: MenuRow) =>
  typeof acts === "function" ? acts() : acts

test("Tab on an action runs it, binds it a key, or frees one of its keys", async () => {
  const keys = action("menu.keys", {
    title: "Every action and its key",
    keys: [{ code: "KeyK", alt: true }],
  })
  const other = action("other", { keys: [{ code: "KeyJ", alt: true }] })
  const row = actionRows(force(keys, other), undefined, true).find(
    ({ title }) => title === keys.title
  )!
  const acts = actsOf(row)
  expect(acts.map((act) => act.title)).toEqual([
    "Run",
    "Add a key…",
    "Free Alt+K",
  ])
  const run = vi.fn()
  acts[0].run?.({ run } as never)
  expect(run).toHaveBeenCalledExactlyOnceWith("menu.keys")

  expect(acts[1].takes?.asks).toBe(
    "Press the keys for “Every action and its key”…"
  )
  // It says whose key it was.
  expect(await acts[1].takes?.take({ code: "KeyJ", alt: true })).toBe(
    "Alt+J runs “Every action and its key” now, not “other”"
  )
  expect(set).toHaveBeenLastCalledWith(
    "keys.toml",
    'binds."Alt+J"',
    '"menu.keys"'
  )
  expect(await acts[2].here?.()).toBe("Alt+K goes to the Pane now")
  expect(set).toHaveBeenLastCalledWith("keys.toml", 'binds."Alt+K"', '"none"')
  set.mockResolvedValue(["K would be typed", "so it is not bound"])
  await expect(acts[1].takes?.take({ code: "KeyK" })).rejects.toMatchObject({
    refusal: { message: "K would be typed; so it is not bound" },
  })
})

test("what is chosen by hand alone in the actions is so in the menu", () => {
  const [row] = actionRows(
    force(action("keys.reset", { byHand: true })),
    undefined,
    true
  )
  expect(row).toMatchObject({ id: "action:keys.reset", byHand: true })
})

test("of the actions that fit the words as well, the usual ones come first, then the shortest", () => {
  const inForce = force(
    action("tab.new", { title: "New tab" }),
    action("pane.new", { title: "New Pane" }),
    action("task.new", { title: "New Task", usual: true }),
    action("Send the message"),
    action("Search"),
    action("Reset")
  )
  for (const rowsOf of [actionRows, sheetRows]) {
    const rows = rowsOf(inForce, undefined, true)
    const found = (words: string) =>
      ranked(rows, words, (row) => [row.title]).map((row) => row.title)
    expect(found("new")).toEqual(["New Task", "New Pane", "New tab"])
    expect(found("se")).toEqual(["Search", "Send the message", "Reset"])
  }
})

test("a family says its keys at once, a run of digits as one", () => {
  const go = (n: number) =>
    action(`go-${n}`, {
      family: "Go to",
      keys: [{ code: `Digit${n}`, alt: true }],
    })
  const [family] = sheetRows(force(go(1), go(2), go(3)), undefined, false)
  expect(family).toMatchObject({ title: "Go to", inside: { sift: Infinity } })
  expect(family.keys).toMatchObject({
    props: { keyOf: { code: "1–3", alt: true } },
  })
})
