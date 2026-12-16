// @vitest-environment happy-dom
import type { Engine, ProjectId } from "@banda/contract"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import { useAsked } from "./asked"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test("a follow the machine ended goes on from where its log stands now, never from its old place (#3783)", async () => {
  const machine = "arc-machine" as ProjectId
  const ends: (() => void)[] = []
  const places: number[] = []
  // Its log is another one, which has not come to the old place.
  const call = vi
    .fn()
    .mockResolvedValueOnce({ at: 500 })
    .mockResolvedValue({ at: 480 })
  const open = { state: "open", machine }
  const host = {
    status: open,
    watch: (heard: (status: unknown) => void) => {
      heard(open)
      return () => {}
    },
    call,
    follow: (
      _: ProjectId,
      after: number,
      _filter: unknown,
      _hear: unknown,
      onEnd: () => void
    ) => {
      places.push(after)
      ends.push(onEnd)
      return () => {}
    },
  } as unknown as Engine
  const kinds = { leads: () => true, elsewhere: () => true }
  const theirs = new Map()
  function Follows() {
    useAsked(host, host, theirs, true, kinds)
    return null
  }
  const root = createRoot(document.createElement("div"))
  await act(async () => root.render(<Follows />))
  expect(places).toEqual([500])
  await act(async () => ends[0]!())
  expect(places).toEqual([500, 480])
  act(() => root.unmount())
})
