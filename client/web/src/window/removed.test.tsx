// @vitest-environment happy-dom
import type { ProjectId } from "@banda/contract"
import { type KeptHosts, Store } from "@banda/core"
import { HostsContext } from "@banda/core/react"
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

const { useRemovedPanes } = await import("./removed")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const entry = (id: string, project: string, args = {}): Entry =>
  ({ id, project, pane: { kind: "a", args } }) as Entry

/** Workspaces that show `shown` alone. */
const showing = (...shown: Entry[]) =>
  ({
    current: 0,
    list: [{ focus: 0, columns: [{ active: 0, entries: shown }] }],
  }) as unknown as Workspaces

test("a removed Project's Panes and the drawer's close, each once; one that alone holds words not sent or not saved stays, and one popped out is left to its window (#3970)", async () => {
  const removed = new Store<(project: ProjectId) => boolean>(() => false)
  const hosts = { removed } as unknown as KeptHosts
  const closed: unknown[] = []
  const change = (how: Change) => closed.push(how({} as Workspaces))
  const close = () => closed.push("drawer")
  const away = new Set(["out"])
  function Window(now: { workspaces: Workspaces; ready?: boolean }) {
    const { workspaces, ready = true } = now
    const drawn = entry("d", "lab")
    useRemovedPanes({ workspaces, change, ready }, away, { drawn, close })
    return null
  }
  const root = createRoot(document.createElement("div"))
  const draw = (workspaces: Workspaces, ready?: boolean) =>
    act(async () =>
      root.render(
        <HostsContext value={hosts}>
          <Window workspaces={workspaces} ready={ready} />
        </HostsContext>
      )
    )

  said.set("file", { edits: "unsaved" })
  said.set("other", { edits: "saved" })
  const all = showing(
    entry("task", "lab"),
    entry("new", "lab", { unsent: true }),
    entry("file", "lab"),
    entry("other", "lab"),
    entry("out", "lab"),
    entry("work", "work")
  )
  await draw(all)
  expect(closed).toEqual([])
  await act(async () => removed.set((project) => project === "lab"))
  expect(closed).toEqual(["task", "other", "drawer"])

  // Drawn again before the engine closed them, they are not asked for
  // twice; one drawn since is, once the workspaces are read.
  const later = showing(entry("task", "lab"), entry("late", "lab"))
  await draw(later, false)
  expect(closed).toEqual(["task", "other", "drawer"])
  await draw(later)
  expect(closed).toEqual(["task", "other", "drawer", "late"])
  act(() => root.unmount())
})
