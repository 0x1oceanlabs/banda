import { expect, test } from "vitest"
import type { Engine } from "../src/engine"
import { atWork, quitAsks } from "../src/quit"

test("Quit asks in one set of words how many Agents work here, Cancel the default (ADR 0086, decision 3)", () => {
  expect(quitAsks({ agents: 1, terminals: 0 }, true)).toEqual({
    title: "An Agent works on this Mac",
    detail: "Quitting Banda stops it too.",
    quit: "Quit anyway",
    cancel: "Cancel",
  })
  expect(quitAsks({ agents: 2, terminals: 0 }, true)).toEqual({
    title: "2 Agents work on this Mac",
    detail: "Quitting Banda stops them too.",
    quit: "Quit anyway",
    cancel: "Cancel",
  })
  expect(quitAsks({ agents: 3, terminals: 0 }, false)?.title).toBe(
    "3 Agents work on this computer"
  )
})

test("Quit counts the terminals where a command runs beside the Agents, as banda stop does (ADR 0175, decision 9)", () => {
  expect(quitAsks({ agents: 0, terminals: 1 }, true)).toMatchObject({
    title: "A terminal works on this Mac",
    detail: "Quitting Banda stops it too.",
  })
  expect(quitAsks({ agents: 1, terminals: 1 }, true)).toMatchObject({
    title: "An Agent and a terminal work on this Mac",
    detail: "Quitting Banda stops them too.",
  })
  expect(quitAsks({ agents: 2, terminals: 3 }, false)?.title).toBe(
    "2 Agents and 3 terminals work on this computer"
  )
})

test("with nothing at work Quit asks nothing", () => {
  expect(quitAsks({ agents: 0, terminals: 0 }, true)).toBeNull()
  expect(quitAsks({ agents: 0, terminals: 0 }, false)).toBeNull()
})

test("Quit counts what works by the engine's machines.at_work alone, and takes an Agent at work where the engine does not answer, so it asks (#3000)", async () => {
  const said = (call: () => Promise<unknown>) => ({ call }) as unknown as Engine
  expect(
    await atWork(said(() => Promise.resolve({ agents: 2, terminals: 1 })))
  ).toEqual({ agents: 2, terminals: 1 })
  expect(await atWork(said(() => Promise.reject(new Error("gone"))))).toEqual({
    agents: 1,
    terminals: 0,
  })
})
