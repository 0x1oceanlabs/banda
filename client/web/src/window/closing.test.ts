import type { ProjectId } from "@banda/contract"
import type { Action } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import { afterEach, expect, test, vi } from "vitest"
import { hearLabels, sayLabel } from "../registry"
import type { Workspaces } from "../tiling/model"
import { asking, Closing, endsOf } from "./closing"

/** A Pane drawn here that says what it shows: a terminal with a program
 * in front says what closing it ends. */
const drawn = (entry: string, ends?: string) => {
  const gone = hearLabels(entry)
  sayLabel(entry, { title: ends ?? "zsh", detail: "~/code", ends })
  return gone
}

const stops: (() => void)[] = []
afterEach(() => {
  for (const stop of stops.splice(0)) stop()
})

test("a Pane says what closing it ends, and the question about it closes on the Person's word, once", () => {
  stops.push(drawn("shell"), drawn("dev", "pnpm dev"))
  expect(endsOf("shell")).toBeUndefined()
  expect(endsOf("dev")).toBe("pnpm dev")
  // A Pane that said nothing here ends nothing.
  expect(endsOf("files")).toBeUndefined()
  const closing = new Closing()
  const close = vi.fn()
  closing.ask("dev", close)
  expect(closing.get()?.entry).toBe("dev")
  // Keep leaves it, and the question goes: a second answer closes nothing.
  closing.answer(false)
  closing.answer(true)
  expect(close).not.toHaveBeenCalled()
  // Close closes it, once.
  closing.ask("dev", close)
  closing.answer(true)
  closing.answer(true)
  expect(close).toHaveBeenCalledOnce()
  // A Window's question is its own.
  closing.ask("dev", close)
  expect(new Closing().get()).toBeUndefined()
})

const pane = (id: string) => ({
  id,
  project: "p" as ProjectId,
  pane: { kind: "terminal.terminal", args: {} } as PaneState,
})
const state: Workspaces = {
  list: [
    {
      id: "w",
      focus: 1,
      columns: [
        { id: "c1", entries: [pane("shell")], active: 0 },
        { id: "c2", entries: [pane("dev")], active: 0 },
      ],
    },
  ],
  current: 0,
}

/** The window's close, as the new window wraps it: what it ran with. */
const wrapped = (over = false, tiled = state) => {
  const run = vi.fn()
  const change = vi.fn()
  const closing = new Closing()
  const on = { uncover: () => over, drawn: () => tiled, change, closing }
  const action = asking({ id: "pane.close", run } as unknown as Action<
    typeof on
  >)
  return {
    on,
    run,
    change,
    closing,
    close: (args?: { entry: string }) => action.run(on, args),
  }
}

test("the key, a × and the sidebar's row close through the same place: a Pane that ends nothing as the close ever ran, one that does asked about first, in front", () => {
  stops.push(drawn("shell"), drawn("dev", "pnpm dev"))
  // The sidebar's row names an idle shell: the close as it is, with what
  // it was given.
  const row = wrapped()
  row.close({ entry: "shell" })
  expect(row.run).toHaveBeenCalledWith(expect.anything(), { entry: "shell" })
  expect(row.change).not.toHaveBeenCalled()
  // The key closes the Pane in focus, which runs a program: it comes in
  // front and waits for the answer.
  const key = wrapped()
  key.close()
  expect(key.run).not.toHaveBeenCalled()
  expect(key.change).toHaveBeenCalledOnce()
  key.closing.answer(true)
  expect(key.run).toHaveBeenCalledWith(expect.anything(), { entry: "dev" })
  // The row of a Pane that runs one is asked about too.
  const named = wrapped()
  named.close({ entry: "dev" })
  expect(named.run).not.toHaveBeenCalled()
  expect(named.closing.get()?.entry).toBe("dev")
})

test("what lies over the Panes goes first, as ever, and no Pane is asked about", () => {
  stops.push(drawn("dev", "pnpm dev"))
  const key = wrapped(true)
  key.close()
  expect(key.closing.get()).toBeUndefined()
  key.closing.answer(true)
  expect(key.run).not.toHaveBeenCalled()
})

test("a key on a Pane that ends nothing is the close itself, with nothing read for it", () => {
  stops.push(drawn("shell"))
  const key = wrapped(true, {
    ...state,
    list: [{ ...state.list[0]!, focus: 0 }],
  })
  key.close()
  // What lies over the Panes is the close's own to take off.
  expect(key.run).toHaveBeenCalledWith(key.on, undefined)
})

test("the key leaves a Task's Agent, which has no ×, but for what lies over it, and takes a Thread beside another's out of the card (row 56; #4248)", () => {
  const thread = (id: string) => ({
    ...pane(id),
    pane: { kind: "agents.thread", args: { thread: id } } as PaneState,
  })
  const task: Workspaces = {
    ...state,
    list: [
      {
        id: "w",
        focus: 0,
        columns: [
          { id: "c1", entries: [thread("agent")], active: 0 },
          { id: "c2", entries: [pane("shell")], active: 0 },
        ],
      },
    ],
  }
  const key = wrapped(false, task)
  key.close()
  expect(key.run).not.toHaveBeenCalled()
  expect(key.change).not.toHaveBeenCalled()
  // What lies over it goes, and the Agent stays.
  const uncover = vi.fn(() => true)
  const over = wrapped(false, task)
  over.on.uncover = uncover
  over.close()
  expect(uncover).toHaveBeenCalledOnce()
  expect(over.run).not.toHaveBeenCalled()
  // A Thread beside another's: the close's own, which takes it out.
  const beside = wrapped(false, {
    ...task,
    beside: [{ host: "other", thread: "agent" }],
  })
  beside.close()
  expect(beside.run).toHaveBeenCalledWith(beside.on, undefined)
  // The tab's × names its Pane: as it was.
  const named = wrapped(false, task)
  named.close({ entry: "agent" })
  expect(named.run).toHaveBeenCalledWith(named.on, { entry: "agent" })
})
