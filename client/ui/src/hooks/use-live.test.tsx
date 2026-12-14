// @vitest-environment happy-dom
import type { Engine, Event, ProjectId } from "@banda/contract"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import {
  type Live,
  type Part,
  READ_AGAIN,
  readPart,
  type Source,
  useLive,
} from "./use-live"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
})
const mounted: ReturnType<typeof createRoot>[] = []
afterEach(() => {
  for (const root of mounted.splice(0)) act(() => root.unmount())
})

const PROJECT = "p" as ProjectId

type View = { at: number; heard: string[] }

/** An engine whose log a test writes into, to who follows it. */
function engineOf() {
  let hear: (event: Event) => void = () => {}
  let seq = 0
  const engine = {
    follow: (
      _project: ProjectId,
      _after: number,
      _filter: unknown,
      onEvent: (event: Event) => void
    ) => {
      hear = onEvent
      return () => {}
    },
  } as unknown as Engine
  const says = (kind: string) =>
    act(async () => hear({ seq: ++seq, kind } as Event))
  return { engine, says }
}

/** A source whose `part` facts read a part of the view, as the test
 * answers it; every other fact is written into the view as it comes. */
function sourceOf() {
  const reads: number[] = []
  const parts: {
    answer: (part: Part<View>) => void
    fail: () => void
  }[] = []
  const source: Source<View> = {
    read: async () => {
      reads.push(reads.length)
      return { at: 0, heard: [] }
    },
    filter: { module: "test" },
    apply: (view, event) =>
      event.kind === "part"
        ? readPart(
            () =>
              new Promise((answer, fail) =>
                parts.push({ answer, fail: () => fail(new Error("gone")) })
              )
          )
        : { ...view, heard: [...view.heard, event.kind] },
  }
  return { source, reads, parts }
}

async function mount(engine: Engine, source: Source<View>) {
  const seen: { now?: Live<View> } = {}
  function Probe() {
    seen.now = useLive(engine, PROJECT, source)
    return null
  }
  const root = createRoot(document.createElement("div"))
  mounted.push(root)
  await act(async () => root.render(<Probe />))
  return () => {
    const now = seen.now!
    return now.state === "ready" ? now.view.heard : null
  }
}

test("the facts that come while a part is read wait, and are applied after it in their order, but those it holds already", async () => {
  const { engine, says } = engineOf()
  const { source, reads, parts } = sourceOf()
  const heard = await mount(engine, source)
  await vi.waitFor(() => expect(heard()).toEqual([]))
  await says("a")
  await says("part")
  await says("b")
  await says("c")
  expect(parts).toHaveLength(1)
  await act(async () =>
    parts[0]!.answer({
      view: (view) => ({ ...view, heard: [...view.heard, "row"] }),
      // It read "b" already.
      covers: (event) => event.kind === "b",
    })
  )
  await vi.waitFor(() => expect(heard()).toEqual(["a", "row", "c"]))
  expect(reads).toHaveLength(1)
})

test("a part that fails to read has the view read whole", async () => {
  const { engine, says } = engineOf()
  const { source, reads, parts } = sourceOf()
  const heard = await mount(engine, source)
  await vi.waitFor(() => expect(heard()).toEqual([]))
  await says("part")
  await act(async () => parts[0]!.fail())
  await vi.waitFor(() => expect(reads).toHaveLength(2))
})

test("a fact that waited and reads the view whole ends those after it", async () => {
  const { engine, says } = engineOf()
  const { source, reads, parts } = sourceOf()
  const whole: Source<View> = {
    ...source,
    apply: (view, event) =>
      event.kind === "whole" ? READ_AGAIN : source.apply(view, event),
  }
  const heard = await mount(engine, whole)
  await vi.waitFor(() => expect(heard()).toEqual([]))
  await says("part")
  await says("whole")
  await says("whole")
  await act(async () =>
    parts[0]!.answer({ view: (view) => view, covers: () => false })
  )
  await vi.waitFor(() => expect(reads).toHaveLength(2))
})
