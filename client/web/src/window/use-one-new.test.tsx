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
const of = (...ids: string[]) =>
  ({ list: ids.map(empty), current: ids.length - 1 }) as unknown as Workspaces

test("as another New comes the spare one is asked to go, once, by the window in front alone; those there as the page starts stay till then", async () => {
  const asked: number[] = []
  let draws = 0
  const change = () => void asked.push(draws)
  const none = new Set<string>()
  const One = ({ on, front }: { on: Workspaces; front: boolean }) => {
    useOneNew(on, none, front, change)
    return null
  }
  const root = createRoot(document.createElement("div"))
  const draw = (front: boolean, ...ids: string[]) => {
    draws++
    return act(() => root.render(<One on={of(...ids)} front={front} />))
  }
  await draw(true, "a", "b")
  await draw(true, "a", "b")
  expect(asked).toEqual([])
  await draw(false, "a", "b", "c")
  expect(asked).toEqual([])
  // In front again: "c" is new to it, and "a" and "b" are spare.
  await draw(true, "a", "b", "c")
  expect(asked).toEqual([4, 4])
  // Drawn gone, then refused and back: not asked again.
  await draw(true, "c")
  await draw(true, "a", "b", "c")
  expect(asked).toEqual([4, 4])
  await act(() => root.unmount())
})
