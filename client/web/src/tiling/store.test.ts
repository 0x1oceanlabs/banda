import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { Workspace } from "@banda/contract/workspaces"
import { afterEach, expect, test, vi } from "vitest"
import { NO_VIEW, type View } from "./arrange"
import { focused } from "./model"
import { keepNext, loadNext, moveOver } from "./store"
import { hear, look, unseen } from "./unheard"

const HOME = "a0000000-0000-4000-8000-000000000001" as ProjectId
const FIRST = { pane: { kind: "a.a", args: {} } }
const EMPTY: Workspace = { id: "empty", columns: [] }
const ABOVE: Workspace = {
  id: "above",
  columns: [
    {
      id: "column",
      full: false,
      panes: [{ id: "pane", project: HOME, kind: "a.a", args: {} }],
    },
  ],
}

/** An engine that took an arrangement before, and has `workspaces` now. */
function took(workspaces: Workspace[]) {
  // Its log is past what the workspaces said last, by another's fact.
  const call = vi.fn(() => Promise.resolve({ at: 9, workspaces }))
  const commandAt = () =>
    Promise.reject(new Refused({ code: "conflict", message: "taken" }))
  return { call, commandAt } as unknown as Engine & { call: typeof call }
}

test.each([
  ["before it hears of the Pane", [EMPTY], 1],
  ["once it has heard of the Pane", [ABOVE, EMPTY], 2],
])(
  "a page reloaded at the first start, before the engine's answer, goes to the first Pane, refused %s (#3711)",
  async (_, heard, at) => {
    const before = hear(unseen(NO_VIEW), [EMPTY], 1).view
    const kept = JSON.parse(JSON.stringify(before)) as View
    const page = hear(unseen(kept), heard, at)
    expect(focused(page.state)).toBeUndefined()
    const there = took([ABOVE, EMPTY])
    const moved = await moveOver(there, HOME, FIRST, () => page.view)
    const aims = look(page, moved!.view)
    const shown = at === 2 ? aims : hear(aims, [ABOVE, EMPTY], 2)
    expect(focused(shown.state)?.id).toBe("pane")
    expect(shown.view.want).toBeUndefined()
  }
)

test("a window that had a Pane in focus stays where it is, on the empty workspace too, and asks nothing", async () => {
  const seen = hear(unseen(NO_VIEW), [ABOVE, EMPTY], 2)
  const gone = look(seen, {
    ...seen.view,
    current: { id: "empty", at: 1 },
  })
  expect(focused(gone.state)).toBeUndefined()
  const engine = took([ABOVE, EMPTY])
  expect(await moveOver(engine, HOME, FIRST, () => gone.view)).toBeUndefined()
  expect(engine.call).not.toHaveBeenCalled()
})

test("a window has no Pane to go to where the engine shows none, nor once the Person opened one meanwhile", async () => {
  const bare = () => NO_VIEW
  expect(await moveOver(took([EMPTY]), HOME, FIRST, bare)).toBeUndefined()
  const opened = hear(unseen(NO_VIEW), [ABOVE, EMPTY], 2).view
  const engine = took([ABOVE, EMPTY])
  const view = () => (engine.call.mock.calls.length > 0 ? opened : NO_VIEW)
  expect(await moveOver(engine, HOME, FIRST, view)).toBeUndefined()
})

afterEach(() => vi.unstubAllGlobals())

/** A device's storage holding `window`, its page at `search`. */
function device(window?: string, search = "") {
  const kept = new Map(window ? [["banda.window", window]] : [])
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => kept.set(key, value),
    removeItem: (key: string) => kept.delete(key),
  })
  vi.stubGlobal("location", { search })
  return kept
}

test("a device that never chose draws the new window, unless its page asks the old one; a choice, the old one too, is kept over both (#4057)", () => {
  device()
  expect(loadNext()).toBe(true)
  device(undefined, "?window=old")
  expect(loadNext()).toBe(false)
  device("new", "?window=old")
  expect(loadNext()).toBe(true)
  const kept = device()
  keepNext(false)
  expect(kept.get("banda.window")).toBe("old")
  expect(loadNext()).toBe(false)
  keepNext(true)
  expect(loadNext()).toBe(true)
  // With no storage, as a page that may not keep any: the default.
  vi.stubGlobal("localStorage", undefined)
  expect(loadNext()).toBe(true)
})
