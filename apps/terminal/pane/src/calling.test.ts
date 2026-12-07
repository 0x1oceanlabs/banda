import type { Engine, ProjectId } from "@banda/contract"
import type { Calls, TerminalId } from "@banda/contract/terminal"
import { expect, test } from "vitest"
import { calledSince, followCalls, looking } from "./calling"
import { terminalPane } from "./TerminalPane"
import { listedOf } from "./TerminalWatch"

const [one, two] = ["t1", "t2"] as TerminalId[]
const project = "p" as ProjectId

const calls: Calls = {
  terminals: [
    {
      terminal: one!,
      called: {
        look: "failed",
        name: "cargo test",
        words: "exit 101 · ran 2m 14s",
        since: 7,
      },
    },
    // It only says it works: no call.
    { terminal: two!, works: { progress: 40 } },
  ],
}

test("a terminal that calls is listed as an item that is no Task, named by what called, which its Pane shows (ADR 0161, decision 1)", () => {
  const listed = listedOf(calls)
  expect(listed).toEqual([
    {
      id: one,
      task: false,
      title: "cargo test",
      mark: "failed",
      changed: 7,
      calls: "exit 101 · ran 2m 14s",
      pane: {
        kind: "terminal.terminal",
        args: { terminal: one, shell: true, done: null },
      },
    },
  ])
  // A Person who looks at that Pane sees it: the Window tells nothing.
  expect(terminalPane.shows?.(listed[0]!.pane.args as never)).toBe(one)
  expect(terminalPane.shows?.({ shell: true, done: null })).toBeNull()
})

test("what a terminal calls for under its Person's eyes is listed nowhere: its Pane says they saw it", () => {
  const away = looking(one!)
  expect(listedOf(calls)).toEqual([])
  away()
  expect(listedOf(calls)).toHaveLength(1)
})

/** An engine that counts its streams of calls, and says what a test
 * gives it. */
function fakeEngine() {
  const streams = new Set<(calls: Calls) => void>()
  let started = 0
  const engine = {
    stream: (_: ProjectId, __: string, ___: object, piece: never) => {
      started += 1
      streams.add(piece)
      return () => void streams.delete(piece)
    },
  } as unknown as Engine
  return {
    engine,
    say: (calls: Calls) => streams.forEach((piece) => piece(calls)),
    open: () => streams.size,
    started: () => started,
  }
}

test("a Project's calls are followed on one stream, however many follow: a Pane in a window of its own, with no Watch, hears them too", () => {
  const { engine, say, open, started } = fakeEngine()
  const heard: Calls[] = []
  const stopWatch = followCalls(engine, project, (calls) => heard.push(calls))
  say(calls)
  // One that follows later hears what was said last, at once.
  const late: Calls[] = []
  const stopPane = followCalls(engine, project, (calls) => late.push(calls))
  expect([started(), late]).toEqual([1, [calls]])
  expect(calledSince(engine, project, one!)).toBe(7)
  expect(calledSince(engine, project, two!)).toBeUndefined()

  // Seen: its engine says it calls no more.
  say({ terminals: [] })
  expect(calledSince(engine, project, one!)).toBeUndefined()
  expect(heard).toHaveLength(2)

  // The stream goes with the last that follows, and a new one starts.
  stopWatch()
  expect(open()).toBe(1)
  stopPane()
  expect(open()).toBe(0)
  const stop = followCalls(engine, project, () => {})
  expect(started()).toBe(2)
  expect(calledSince(engine, project, one!)).toBeUndefined()
  stop()
})
