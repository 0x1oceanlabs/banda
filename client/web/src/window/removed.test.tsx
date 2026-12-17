// @vitest-environment happy-dom
import type { ProjectId } from "@banda/contract"
import { type KeptHosts, Store } from "@banda/core"
import type { PaneState } from "@banda/ui/pane"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import type { Change } from "../tiling/arrange"
import type { Entry, Workspaces } from "../tiling/model"

const said = new Map<string, { edits?: string }>()
vi.mock("../registry", () => ({
  unsentIn: ({ args }: PaneState) => "unsent" in (args as object),
  saidNow: () => said,
}))
vi.mock("../tiling/opening", () => ({ closing: (pane: string) => pane }))

const { useRemovedClose } = await import("./removed")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const entry = (id: string, project: string, args = {}): Entry =>
  ({ id, project, pane: { kind: "a", args } }) as Entry

const showing = (...shown: Entry[]) =>
  ({
    current: 0,
    list: [{ focus: 0, columns: [{ active: 0, entries: shown }] }],
  }) as unknown as Workspaces

test("a removed Project's Panes and drawer close, each once, and one that alone holds words not sent or not saved stays (#3970)", async () => {
  const gone = new Store<(project: ProjectId) => boolean>(() => false)
  const hosts = { removed: gone } as unknown as KeptHosts
  const closed: unknown[] = []
  const change = (how: Change) => closed.push(how({} as Workspaces))
  const close = vi.fn()
  const drawn = entry("d", "lab")
  function Window({ shown, ready }: { shown: Workspaces; ready: boolean }) {
    useRemovedClose(hosts, shown, change, ready, { drawn, close })
    return null
  }
  const root = createRoot(document.createElement("div"))
  const draw = (shown: Workspaces, ready = true) =>
    act(async () => root.render(<Window shown={shown} ready={ready} />))

  said.set("file", { edits: "unsaved" })
  said.set("other", { edits: "saved" })
  const all = showing(
    entry("task", "lab"),
    entry("new", "lab", { unsent: true }),
    entry("file", "lab"),
    entry("other", "lab"),
    entry("work", "work")
  )
  await draw(all)
  expect(closed).toEqual([])

  await act(async () => gone.set((project) => project === "lab"))
  expect(closed).toEqual(["task", "other"])
  expect(close).toHaveBeenCalledOnce()

  // Drawn again before the engine closed them: not asked for twice; one
  // that came back to the arrangement since is.
  await draw(showing(entry("task", "lab"), entry("late", "lab")))
  expect(closed).toEqual(["task", "other", "late"])
  act(() => root.unmount())
})
