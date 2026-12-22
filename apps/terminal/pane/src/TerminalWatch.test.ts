import type { ProjectId } from "@banda/contract"
import type { Calls, TerminalId } from "@banda/contract/terminal"
import type { InboxPiece } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { terminalInbox } from "./TerminalWatch"

const project = "p" as ProjectId

test("the inbox says a Project's terminal calls whole each time, and nothing else of them", () => {
  const calls: Calls = {
    terminals: [
      {
        terminal: "t" as TerminalId,
        called: {
          look: "asking",
          name: "sh",
          words: "rang the bell",
          since: 1,
        },
      },
    ],
  }
  const listed = { type: "listed", project, module: "terminal", list: calls }
  const view = terminalInbox.take(undefined, listed as InboxPiece)
  expect(view).toEqual(calls)
  const doing = { type: "doing", project, module: "terminal", piece: {} }
  expect(terminalInbox.take(view, doing as InboxPiece)).toBe(view)
  // How far a program is, said again, draws nothing again.
  const works = { progress: 40 }
  const further = {
    ...listed,
    list: { terminals: [{ ...calls.terminals[0], works }] },
  }
  expect(terminalInbox.take(view, further as InboxPiece)).toBe(view)
  const none = { ...listed, list: { terminals: [] } }
  expect(terminalInbox.take(view, none as InboxPiece)).toEqual({
    terminals: [],
  })
})
