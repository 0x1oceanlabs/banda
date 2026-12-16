import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { Workspace } from "@banda/contract/workspaces"
import { beforeEach, expect, test, vi } from "vitest"
import { NO_VIEW } from "./arrange"
import { focused } from "./model"
import { keepView, loadView, moveOver } from "./store"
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
  const call = vi.fn(() => Promise.resolve({ at: 2, workspaces }))
  const commandAt = () =>
    Promise.reject(new Refused({ code: "conflict", message: "taken" }))
  return { call, commandAt } as unknown as Engine & { call: typeof call }
}

beforeEach(() => {
  const held = new Map<string, string>()
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => held.get(key) ?? null,
    setItem: (key: string, value: string) => held.set(key, value),
    removeItem: (key: string) => held.delete(key),
  })
  return () => vi.unstubAllGlobals()
})

test.each([
  ["before it hears of the Pane", [EMPTY], 1],
  ["once it has heard of the Pane", [ABOVE, EMPTY], 2],
])(
  "a page reloaded at the first start, before the engine's answer, goes to the first Pane, refused %s (#3711)",
  async (_, heard, at) => {
    keepView(hear(unseen(NO_VIEW), [EMPTY], 1).view)
    const page = hear(unseen(loadView()), heard, at)
    expect(focused(page.state)).toBeUndefined()
    keepView(page.view)
    const moved = await moveOver(took([ABOVE, EMPTY]), HOME, FIRST)
    expect(moved?.at).toBe(2)
    const shown = hear(look(page, moved!.view), [ABOVE, EMPTY], 2)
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
  keepView(gone.view)
  const engine = took([ABOVE, EMPTY])
  expect(await moveOver(engine, HOME, FIRST)).toBeUndefined()
  expect(engine.call).not.toHaveBeenCalled()
})

test("a window whose engine shows no Pane has none to go to", async () => {
  expect(await moveOver(took([EMPTY]), HOME, FIRST)).toBeUndefined()
})
