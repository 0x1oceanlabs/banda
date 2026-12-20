// @vitest-environment happy-dom
/**
 * The Apps hear the Tiling once the Window drew a change of it, as a Pane
 * moved with the focus where it was, which Here tells not (#4369).
 */
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test } from "vitest"
import { start, type Workspaces } from "../tiling/model"
import { useTiled } from "./here"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test("the Tiling is told once the Window drew other workspaces, and not for a drawing of the same (#4369)", () => {
  let drawn: Workspaces = start()
  let tiled: ReturnType<typeof useTiled> | undefined
  const Window = ({ n }: { n: number }) => {
    tiled = useTiled(() => drawn)
    return <i data-n={n} />
  }
  const root = createRoot(document.createElement("div"))
  act(() => root.render(<Window n={0} />))
  let told = 0
  tiled!.subscribe(() => told++)
  // Drawn again with the same workspaces: nothing to tell.
  act(() => root.render(<Window n={1} />))
  expect(told).toBe(0)
  // Others, as a Pane moved, then drawn: told once, with what it drew.
  drawn = { ...drawn, current: 0 }
  act(() => root.render(<Window n={2} />))
  expect(told).toBe(1)
  expect(tiled!.get()).toBe(drawn)
  act(() => root.unmount())
})
