// @vitest-environment happy-dom
import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import type { Entry, Workspaces } from "../tiling/model"

const closed: string[] = []
let follow: (ids: ReadonlySet<string>) => void
const popped = {
  follow: (hear: typeof follow) => {
    follow = hear
  },
  close: (id: string) => closed.push(id),
}
// The desktop's, which has windows of their own.
vi.mock("./here", () => ({ useOwnWindow: () => "window" }))
vi.mock("../boot", () => ({ device: { popped } }))
vi.mock("../registry", () => ({
  leads: (entry: Entry) => entry.id === "task",
}))
vi.mock("../tiling/opening", () => ({ pickOf: vi.fn() }))

const { usePoppedOut } = await import("./popped-out")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

// The focus stays on Files while its Task goes to a window of its own.
const workspaces: Workspaces = {
  current: 0,
  list: [
    {
      id: "work",
      focus: 1,
      columns: ["task", "files"].map((id) => ({
        id,
        group: "a",
        active: 0,
        entries: [{ id, project: "p" as ProjectId, pane: {} as PaneState }],
      })),
    },
  ],
}

test("return the focused Pane to the right window, even when its Task took it along", async () => {
  let windows!: ReturnType<typeof usePoppedOut>
  function Window() {
    windows = usePoppedOut(() => workspaces, workspaces)
    return null
  }
  const root = createRoot(document.createElement("div"))
  await act(async () => root.render(<Window />))
  const out = (...ids: string[]) => act(async () => follow(new Set(ids)))

  await out("files")
  expect([...windows.away]).toEqual(["files"])
  windows.togglePopOut()
  expect(closed.splice(0)).toEqual(["files"])

  await out("files", "task")
  // The Window folds a Pane's own window into its Task's.
  expect(closed.splice(0)).toEqual(["files"])
  await out("task")
  expect(windows.away.has("files")).toBe(true)
  windows.togglePopOut()
  expect(closed.splice(0)).toEqual(["task"])

  await out()
  expect(windows.away.has("files")).toBe(false)
  act(() => root.unmount())
})
