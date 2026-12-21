// @vitest-environment happy-dom
import type { Engine, Event, ProjectId } from "@banda/contract"
import { act, useState } from "react"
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
import { TileBox, TileContext } from "../lib/tile"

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

async function mount(engine: Engine, source: Source<View>, tile?: TileBox) {
  const seen: { now?: Live<View>; again?: () => void } = {}
  function Probe() {
    const [round, setRound] = useState(0)
    seen.again = () => setRound(round + 1)
    seen.now = useLive(engine, PROJECT, source, round)
    return null
  }
  const root = createRoot(document.createElement("div"))
  mounted.push(root)
  const probe = <Probe />
  await act(async () =>
    root.render(tile ? <TileContext value={tile}>{probe}</TileContext> : probe)
  )
  const heard = () => {
    const now = seen.now!
    return now.state === "ready" ? now.view.heard : null
  }
  /** Asks for a new round. */
  const round = () => act(async () => seen.again!())
  return Object.assign(heard, { round })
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

/** A source read again at every fact: `reads` counts its reads, and
 * says whether they answer. */
function againOf() {
  const reads = { count: 0, answer: true }
  const source: Source<View> = {
    read: async () => {
      const heard = [`read ${++reads.count}`]
      return reads.answer ? { at: 0, heard } : new Promise<View>(() => {})
    },
    filter: { module: "test" },
    apply: () => READ_AGAIN,
  }
  return { source, reads }
}

const passes = (ms: number) =>
  act(() => new Promise((done) => setTimeout(done, ms)))

test.each([false, true])(
  "a view waits for the next answer only when requested (clearOnRead: %s)",
  async (clearOnRead) => {
    const { engine, says } = engineOf()
    const { source, reads } = againOf()
    if (clearOnRead) source.clearOnRead = true
    const heard = await mount(engine, source)
    expect(heard()).toEqual(["read 1"])
    reads.answer = false
    await says("changed")
    expect(heard()).toEqual(clearOnRead ? null : ["read 1"])
    reads.answer = true
    await heard.round()
    expect(heard()).toEqual(["read 3"])
  }
)

test("a view read again in a hidden Tile is held, and drawn as the Tile shows, though it is read once more then", async () => {
  const { engine, says } = engineOf()
  const { source, reads } = againOf()
  const tile = new TileBox()
  tile.configure("hidden")
  const heard = await mount(engine, source, tile)
  // The first is drawn at once, hidden or not.
  await vi.waitFor(() => expect(heard()).toEqual(["read 1"]))
  await says("a")
  await says("b")
  expect(reads.count).toBe(3)
  await passes(100)
  expect(heard()).toEqual(["read 1"])
  reads.answer = false
  await says("c")
  await act(async () => tile.configure("shown"))
  await vi.waitFor(() => expect(heard()).toEqual(["read 3"]))
})

test("facts that come often do not keep a hidden Tile from drawing once its while is up", async () => {
  const { engine, says } = engineOf()
  const { source } = againOf()
  const tile = new TileBox()
  // As a Tile that moves holds: a tenth of a second.
  tile.configure("moving")
  const heard = await mount(engine, source, tile)
  await vi.waitFor(() => expect(heard()).toEqual(["read 1"]))
  for (let each = 0; each < 8; each++) {
    await says("a")
    await passes(30)
  }
  expect(heard()).not.toEqual(["read 1"])
})

test("outside a Tile a view read again is drawn at once, while the window is away too", async () => {
  const { engine, says } = engineOf()
  const { source } = againOf()
  const away = vi.spyOn(document, "visibilityState", "get")
  away.mockReturnValue("hidden")
  document.dispatchEvent(new window.Event("visibilitychange"))
  try {
    const heard = await mount(engine, source)
    await vi.waitFor(() => expect(heard()).toEqual(["read 1"]))
    await says("a")
    expect(heard()).toEqual(["read 2"])
  } finally {
    away.mockRestore()
    document.dispatchEvent(new window.Event("visibilitychange"))
  }
})

test("a new round's answer is the next view drawn, not one that waited", async () => {
  const { engine, says } = engineOf()
  const { source, reads } = againOf()
  const tile = new TileBox()
  tile.configure("moving")
  const heard = await mount(engine, source, tile)
  await vi.waitFor(() => expect(heard()).toEqual(["read 1"]))
  await says("a")
  reads.answer = false
  await heard.round()
  await passes(200)
  expect(reads.count).toBe(3)
  expect(heard()).toEqual(["read 1"])
})
