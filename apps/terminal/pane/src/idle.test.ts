import type { TerminalId, Title } from "@banda/contract/terminal"
import { expect, test } from "vitest"
import { forgetRuns, heardRuns } from "./idle"
import { NEW_TERMINAL, terminalPane } from "./TerminalPane"

const title = (runs?: boolean): Title => ({
  program: "zsh",
  folder: "~/code",
  path: "/home/roma/code",
  home: "/home/roma",
  ...(runs !== undefined && { runs }),
})

test("beside a Task that moved, a shell that waits is put again as a fresh one, and one that runs a program or that the engine said nothing of stays (ADR 0150, decision 6)", () => {
  const terminal = "t1" as TerminalId
  const args = { ...NEW_TERMINAL, terminal, title: "zsh" }
  const moved = (there: { copy?: string } = {}) =>
    terminalPane.moved?.(args, there)
  // Nothing heard of it yet: it stays.
  expect(moved()).toBeUndefined()
  heardRuns(terminal, title(true))
  expect(moved()).toBeUndefined()
  heardRuns(terminal, title(false))
  expect(moved()).toEqual(NEW_TERMINAL)
  expect(moved({ copy: "feed" })).toEqual({ ...NEW_TERMINAL, copy: "feed" })
  // A program a terminal was opened with is no shell.
  expect(terminalPane.moved?.({ ...args, shell: false }, {})).toBeUndefined()
  // An older engine's title says nothing: what was heard is forgotten.
  heardRuns(terminal, title())
  expect(moved()).toBeUndefined()
  heardRuns(terminal, title(false))
  forgetRuns(terminal)
  expect(moved()).toBeUndefined()
})
