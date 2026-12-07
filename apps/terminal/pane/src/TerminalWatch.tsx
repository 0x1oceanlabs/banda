import { sameData } from "@banda/core/react"
import type { Calls } from "@banda/contract/terminal"
import {
  type Listed,
  paneOf,
  type Watch,
  type WatchProps,
} from "@banda/ui/pane"
import { useEffect } from "react"
import { followCalls, lookedAt } from "./calling"
import { terminalPane } from "./TerminalPane"

/**
 * What a Project's terminals call their Person for (ADR 0161, decision
 * 1): it follows `terminal.calls` and lists each terminal that calls as
 * an item that is no Task, so the Window tells of it as of a Task's call:
 * nothing while they look at it, its sound, a toast, a system
 * notification, and the bar's Mark. An engine that does not say them yet
 * lists none.
 */
export const terminalWatch: Watch = { Watch: TerminalWatch }

/**
 * `calls` as the Window's items: each terminal that calls, by its ID,
 * which its Pane shows, and no Task. It is named by what called, as the
 * command that ended, its words are the call's, and a click goes to its
 * Pane. One that only says it works is not listed yet, and neither is
 * one its Person looks at, whose Pane says they saw it.
 */
export const listedOf = ({ terminals }: Calls): Listed[] =>
  terminals.flatMap(({ terminal, called }) =>
    called && !lookedAt(terminal)
      ? [
          {
            id: terminal,
            task: false as const,
            title: called.name,
            mark: called.look,
            changed: called.since,
            calls: called.words,
            pane: paneOf(terminalPane, { terminal, shell: true, done: null }),
          },
        ]
      : []
  )

function TerminalWatch({ engine, project, report }: WatchProps) {
  useEffect(() => {
    let last: Listed[] | undefined
    return followCalls(engine, project, (calls) => {
      const listed = listedOf(calls)
      // What only says how far a program is changes no list.
      if (last && sameData(last, listed)) return
      last = listed
      report({ listed })
    })
  }, [engine, project, report])
  return null
}
