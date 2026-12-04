/** A Pane in a Copy reaches its engine through `Engine.in` (ADR 0145,
 * decision 10): the same connection, and what it asks of its Project
 * names the Copy. */
import { Engine, type ProjectId } from "@banda/contract"
import { afterEach, expect, test, vi } from "vitest"
import { Socket } from "./testing"

const PROJECT = "01a23931-3c5b-769c-a39f-10bd1bf3877b" as ProjectId
type Frame = { type: string; method?: string; project?: string; copy?: string }

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

async function open() {
  vi.useFakeTimers()
  vi.stubGlobal("WebSocket", Socket)
  Socket.opened = []
  const engine = new Engine(async () => ({ url: "ws://x/y", secret: "s" }))
  engine.watch(() => undefined)
  await vi.advanceTimersByTimeAsync(0)
  const socket = Socket.opened[0]!
  socket.say({ type: "welcome", protocol: 1, at: 0 })
  await vi.advanceTimersByTimeAsync(0)
  const asked = () =>
    (socket.sent as Frame[]).filter(
      ({ type }) => type === "call" || type === "stream"
    )
  return { engine, asked }
}

test("a Copy's view names the Copy in what it asks of its Project, on the engine's own connection", async () => {
  const { engine, asked } = await open()
  const there = engine.in("quiet-sounds-3f2a")
  void there.call("git.status", null as never, { project: PROJECT })
  void there.command("git.stage" as never, {} as never, PROJECT)
  there.stream(
    PROJECT,
    "git.watch" as never,
    null as never,
    () => undefined,
    () => undefined
  )
  // The engine itself names none.
  void engine.call("git.status", null as never, { project: PROJECT })
  await vi.advanceTimersByTimeAsync(0)
  // In whatever order they went: a command waits its turn.
  const said = asked().map(({ method, copy }) => `${method} ${copy}`)
  expect(said.sort()).toEqual([
    "git.stage quiet-sounds-3f2a",
    "git.status quiet-sounds-3f2a",
    "git.status undefined",
    "git.watch quiet-sounds-3f2a",
  ])
  expect(Socket.opened).toHaveLength(1)
})

test("what is no Project's goes as it is: the kernel's own, the window's, and a call that names no Project", async () => {
  const { engine, asked } = await open()
  const there = engine.in("c1")
  void there.call("projects.list", null as never)
  void there.call("projects.copies", { project: PROJECT }, { project: PROJECT })
  void there.call("machines.list" as never, null as never)
  await vi.advanceTimersByTimeAsync(0)
  expect(asked().map(({ copy }) => copy)).toEqual([
    undefined,
    undefined,
    undefined,
  ])
})

test("with no Copy it is the engine itself, and one Copy's view is one object", async () => {
  const { engine } = await open()
  expect(engine.in(undefined)).toBe(engine)
  expect(engine.in("c1")).toBe(engine.in("c1"))
  expect(engine.in("c1")).not.toBe(engine.in("c2"))
  // A view's view is the engine's: it names the Copy asked last.
  expect(engine.in("c1").in("c2")).toBe(engine.in("c2"))
  expect(engine.in("c1").status).toBe(engine.status)
})
