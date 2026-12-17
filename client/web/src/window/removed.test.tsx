// @vitest-environment happy-dom
import type { ProjectId } from "@banda/contract"
import { type KeptHosts, Store } from "@banda/core"
import type { PaneState } from "@banda/ui/pane"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import type { Entry } from "../tiling/model"

const said = new Map<string, { edits?: string }>()
vi.mock("../registry", () => ({
  unsentIn: ({ args }: PaneState) => "unsent" in (args as object),
  saidNow: () => said,
}))

const { useRemovedClose } = await import("./removed")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const entry = (id: string, project: string, args = {}): Entry =>
  ({ id, project, pane: { kind: "a", args } }) as Entry

test("a removed Project's Panes close, each once, and one that alone holds words not sent or not saved stays (#3970)", async () => {
  const gone = new Store<(project: ProjectId) => boolean>(() => false)
  const hosts = { removed: gone } as unknown as KeptHosts
  const closed: string[] = []
  const close = ({ id }: Entry) => closed.push(id)
  function Window({ shown }: { shown?: readonly Entry[] | Entry }) {
    useRemovedClose(hosts, shown, close)
    return null
  }
  const root = createRoot(document.createElement("div"))
  const draw = (shown?: readonly Entry[] | Entry) =>
    act(async () => root.render(<Window shown={shown} />))

  said.set("file", { edits: "unsaved" })
  said.set("other", { edits: "saved" })
  await draw([
    entry("task", "lab"),
    entry("new", "lab", { unsent: true }),
    entry("file", "lab"),
    entry("other", "lab"),
    entry("work", "work"),
  ])
  expect(closed).toEqual([])
  await act(async () => gone.set((project) => project === "lab"))
  expect(closed).toEqual(["task", "other"])

  // Drawn again before the engine closed them, they are not asked for
  // twice; one drawn since is.
  await draw([entry("task", "lab"), entry("late", "lab")])
  expect(closed).toEqual(["task", "other", "late"])
  // The drawer's one Pane, or none.
  await draw(entry("drawer", "lab"))
  await draw()
  expect(closed).toEqual(["task", "other", "late", "drawer"])
  act(() => root.unmount())
})
