// @vitest-environment happy-dom
import type { ProjectId } from "@banda/contract"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test } from "vitest"
import type { Workspaces } from "../tiling/model"
import { useOneNew } from "./one-new"

const empty = (id: string) => ({
  columns: [
    {
      id: `c-${id}`,
      entries: [
        {
          id,
          project: "p1" as ProjectId,
          pane: {
            kind: "agents.task",
            args: { thread: null, harness: "", title: "" },
          },
        },
      ],
      active: 0,
    },
  ],
  focus: 0,
  id: `w-${id}`,
})
const two = () =>
  ({ list: [empty("a"), empty("b")], current: 1 }) as unknown as Workspaces

test("a spare New is asked to go once, by the window in front alone: refused, it is not asked again at each change", async () => {
  let asked = 0
  const change = () => void asked++
  const none = new Set<string>()
  const One = ({ on, front }: { on: Workspaces; front: boolean }) => {
    useOneNew(on, none, front, change)
    return null
  }
  const root = createRoot(document.createElement("div"))
  const draw = (front: boolean) =>
    act(() => root.render(<One on={two()} front={front} />))
  await draw(false)
  expect(asked).toBe(0)
  await draw(true)
  await draw(true)
  await draw(true)
  expect(asked).toBe(1)
  await act(() => root.unmount())
})
