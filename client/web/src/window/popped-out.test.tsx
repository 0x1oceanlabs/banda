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

test.each([false, true])(
  "return the focused Pane to the right window (next = %s)",
  async (next) => {
    let windows!: ReturnType<typeof usePoppedOut>
    function Window({ card }: { card: boolean }) {
      windows = usePoppedOut(() => workspaces, workspaces, card)
      return null
    }
    const root = createRoot(document.createElement("div"))
    const draw = (card: boolean) =>
      act(async () => root.render(<Window card={card} />))
    await draw(next)
    const out = (...ids: string[]) => act(async () => follow(new Set(ids)))

    await out("files")
    expect([...windows.away]).toEqual(["files"])
    windows.togglePopOut()
    expect(closed.splice(0)).toEqual(["files"])

    await out("files", "task")
    // Only the new window folds a Pane's own window into its Task's.
    expect(closed.splice(0)).toEqual(next ? ["files"] : [])
    if (next) await out("task")
    expect(windows.away.has("files")).toBe(true)
    windows.togglePopOut()
    expect(closed.splice(0)).toEqual([next ? "task" : "files"])

    await out("task")
    expect(windows.away.has("files")).toBe(next)
    await draw(!next)
    expect(closed.splice(0)).toEqual(["task"])
    act(() => root.unmount())
  }
)
