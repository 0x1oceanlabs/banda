import { sameData } from "@banda/core/react"
import type { Calls } from "@banda/contract/terminal"
import {
  type Inboxed,
  type Listed,
  paneOf,
  type Watch,
  type WatchProps,
} from "@banda/ui/pane"
import { useEffect, useMemo } from "react"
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

/** `report`, told of `calls` only as what it lists changed: what only
 * says how far a program is changes no list. */
function reporting(report: WatchProps["report"]) {
  let last: Listed[] | undefined
  return (calls: Calls) => {
    const listed = listedOf(calls)
    if (last && sameData(last, listed)) return
    last = listed
    report({ listed })
  }
}

function TerminalWatch({ engine, project, report }: WatchProps) {
  useEffect(
    () => followCalls(engine, project, reporting(report)),
    [engine, project, report]
  )
  return null
}

/** What `calls` calls for, without how far each program is. */
const callsOf = ({ terminals }: Calls) =>
  terminals.map(({ terminal, called }) => [terminal, called])

/**
 * What a Project's terminals call for, as its machine's inbox says it
 * (`calls.inbox`, P4-5b): each change its calls whole, as `terminal.calls`
 * says them, and nothing read of each Project here. The same view while
 * they call for the same, so how far a program is draws nothing again.
 */
export const terminalInbox: Inboxed<Calls> = {
  take: (view, piece) => {
    if (piece.type !== "listed") return view
    const calls = piece.list as unknown as Calls
    return view && sameData(callsOf(view), callsOf(calls)) ? view : calls
  },
  Watch: function TerminalInbox({
    report,
    view,
  }: WatchProps & { view: Calls }) {
    const told = useMemo(() => reporting(report), [report])
    useEffect(() => told(view), [told, view])
    return null
  },
}
