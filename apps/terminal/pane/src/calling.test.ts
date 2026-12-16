import type { Engine, ProjectId, Refusal } from "@banda/contract"
import type { Calls, TerminalId } from "@banda/contract/terminal"
import { expect, test } from "vitest"
import {
  callingOf,
  followCalls,
  labelOf,
  looking,
  saidOf,
  sayLabel,
} from "./calling"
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
  // Two Panes of it looked at: one looked away from, the other still is.
  const other = looking(one!)
  away()
  expect(listedOf(calls)).toEqual([])
  other()
  expect(listedOf(calls)).toHaveLength(1)
})

test("a terminal's Pane is called by what called while it calls, with its Mark and time; at work, by how far it is; running, since when (ADR 0161, decision 5)", () => {
  const title = {
    program: "zsh",
    folder: "~/code",
    path: "/home/me/code",
    home: null,
  }
  const zsh = { title: "zsh", detail: "~/code" }
  const [failed, working] = calls.terminals
  expect(labelOf(title, undefined, false)).toEqual(zsh)
  // A program its shell runs in front is what closing the Pane ends.
  expect(
    labelOf({ ...title, program: "pnpm dev", runs: true }, undefined, false)
  ).toEqual({ title: "pnpm dev", detail: "~/code", ends: "pnpm dev" })
  expect(labelOf({ ...title, runs: false }, undefined, false)).toEqual(zsh)
  // The command that called, not the shell that is back in front.
  expect(labelOf(title, failed, false)).toEqual({
    title: "cargo test",
    detail: "~/code",
    mark: "failed",
    since: 7,
    says: "exit 101 · ran 2m 14s",
  })
  // A Person who looks at it sees what it calls for: no Mark.
  expect(labelOf(title, failed, true)).toEqual(zsh)
  expect(labelOf(title, working, false)).toEqual({
    ...zsh,
    mark: "working",
    progress: 40,
  })
  // A command that runs says since when, quiet; a program that says it
  // works, and not how far, too.
  expect(labelOf(title, { terminal: two!, runs: 3 }, true)).toEqual({
    ...zsh,
    since: 3,
  })
  expect(
    labelOf(
      title,
      { terminal: two!, runs: 3, works: { words: "Builds" } },
      false
    )
  ).toEqual({ ...zsh, mark: "working", since: 3, says: "Builds" })
})

/** An engine that counts its streams of calls, and says what a test
 * gives it. */
function fakeEngine() {
  const streams = new Set<(calls: Calls) => void>()
  const ends = new Set<(refusal?: Refusal) => void>()
  let started = 0
  const engine = {
    stream: (
      _: ProjectId,
      __: string,
      ___: object,
      piece: never,
      end: (refusal?: Refusal) => void
    ) => {
      started += 1
      streams.add(piece)
      ends.add(end)
      return () => {
        streams.delete(piece)
        ends.delete(end)
      }
    },
  } as unknown as Engine
  return {
    engine,
    say: (calls: Calls) => streams.forEach((piece) => piece(calls)),
    /** Refuses what is heard, and keeps it, as the client does. */
    forbid: () =>
      ends.forEach((end) => end({ code: "forbidden", message: "No." })),
    end: () => {
      for (const end of ends) end()
      streams.clear()
      ends.clear()
    },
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
  const first = callingOf(engine, project, one!)
  expect(first?.called?.since).toBe(7)
  expect(callingOf(engine, project, two!)?.called).toBeUndefined()
  // Said again the same, as another says how far it is, it is the same
  // object: its Pane is not drawn again.
  say({ terminals: [calls.terminals[0]!, { terminal: two!, works: {} }] })
  expect(callingOf(engine, project, one!)).toBe(first)

  // Seen: its engine says it calls no more.
  say({ terminals: [] })
  expect(callingOf(engine, project, one!)).toBeUndefined()
  expect(heard).toHaveLength(3)

  // The stream goes with the last that follows, and a new one starts.
  stopWatch()
  expect(open()).toBe(1)
  stopPane()
  expect(open()).toBe(0)
  const stop = followCalls(engine, project, () => {})
  expect(started()).toBe(2)
  expect(callingOf(engine, project, one!)).toBeUndefined()
  stop()
})

test("a stream that ended says none, and the next to follow starts it again", () => {
  const { engine, say, end, started } = fakeEngine()
  const heard: Calls[] = []
  const stopWatch = followCalls(engine, project, (calls) => heard.push(calls))
  say(calls)
  end()
  expect(heard.at(-1)).toEqual({ terminals: [] })
  const stopPane = followCalls(engine, project, () => {})
  expect(started()).toBe(2)
  say(calls)
  expect(callingOf(engine, project, one!)?.called?.since).toBe(7)
  stopPane()
  stopWatch()
})

test("a stream the Person's role does not reach says none, and is heard once it does, by itself or asked by the next to follow", () => {
  const { engine, say, forbid, open, started } = fakeEngine()
  const heard: Calls[] = []
  const stop = followCalls(engine, project, (calls) => heard.push(calls))
  forbid()
  expect(heard.splice(0)).toEqual([{ terminals: [] }])
  // An engine that keeps it says it as the role is raised.
  say(calls)
  expect(heard.splice(0)).toEqual([calls])
  // One from before does not: the next to follow asks it anew, for all.
  forbid()
  const stopPane = followCalls(engine, project, () => {})
  expect([started(), open()]).toEqual([2, 1])
  say(calls)
  expect(heard).toEqual([{ terminals: [] }, calls])
  stop()
  stopPane()
  expect(open()).toBe(0)
})

test("what a terminal's Pane said it is called is forgotten only by the Pane that said it", () => {
  const title = { title: "zsh", detail: null }
  const later = { title: "cargo test", detail: null }
  const forgetFirst = sayLabel(one!, title)
  const forgetSecond = sayLabel(one!, later)
  // The first Pane goes: the second's stays.
  forgetFirst()
  expect(saidOf(one!)).toBe(later)
  forgetSecond()
  expect(saidOf(one!)).toBeUndefined()
})
