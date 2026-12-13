import type { ProjectId } from "@banda/contract"
import type { Action } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import { afterEach, expect, test, vi } from "vitest"
import { hearLabels, sayLabel } from "../registry"
import type { Workspaces } from "../tiling/model"
import { answer, asking, closeBy, endsOf } from "./closing"

/** A Pane drawn here that says what it shows: a terminal with a program
 * in front says what closing it ends. */
const drawn = (entry: string, ends?: string) => {
  const gone = hearLabels(entry)
  sayLabel(entry, { title: ends ?? "zsh", detail: "~/code", ends })
  return gone
}

const stops: (() => void)[] = []
afterEach(() => {
  answer(false)
  for (const stop of stops.splice(0)) stop()
})

test("a close closes at once, but where the Pane says what closing it ends: then it waits for the Person's word", () => {
  stops.push(drawn("shell"), drawn("dev", "pnpm dev"))
  expect(endsOf("shell")).toBeUndefined()
  expect(endsOf("dev")).toBe("pnpm dev")
  // A Pane that said nothing here closes at once too.
  expect(endsOf("files")).toBeUndefined()
  const close = vi.fn()
  closeBy("shell", close)
  closeBy("files", close)
  expect(close).toHaveBeenCalledTimes(2)
  closeBy("dev", close)
  expect(close).toHaveBeenCalledTimes(2)
  // Keep leaves it, and the question goes: a second answer closes nothing.
  answer(false)
  answer(true)
  expect(close).toHaveBeenCalledTimes(2)
  // Close closes it, once.
  closeBy("dev", close)
  answer(true)
  answer(true)
  expect(close).toHaveBeenCalledTimes(3)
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
const wrapped = (over = false) => {
  const run = vi.fn()
  const change = vi.fn()
  const on = { uncover: () => over, drawn: () => state, change }
  const action = asking({ id: "pane.close", run } as unknown as Action<
    typeof on
  >)
  return {
    run,
    change,
    close: (args?: { entry: string }) => action.run(on, args),
  }
}

test("the key and the sidebar's row close through the same place: the Pane in focus or the one named, asked about first where it says what it ends", () => {
  stops.push(drawn("shell"), drawn("dev", "pnpm dev"))
  // The sidebar's row names an idle shell: closed at once, by its id.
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
  answer(true)
  expect(key.run).toHaveBeenCalledWith(expect.anything(), { entry: "dev" })
})

test("what lies over the Panes goes first, as ever, and no Pane is asked about", () => {
  stops.push(drawn("dev", "pnpm dev"))
  const key = wrapped(true)
  key.close()
  answer(true)
  expect(key.run).not.toHaveBeenCalled()
})
