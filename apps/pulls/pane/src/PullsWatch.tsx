import { useCallback, useEffect, useMemo, useState } from "react"
import type { Listed as Pulls } from "@banda/contract/pulls"
import { sameData, useStore } from "@banda/core/react"
import type { Inboxed, Lists, Watch, WatchProps } from "@banda/ui/pane"
import { itemsOf, threadsIn } from "./items"
import { items } from "./threads"

/**
 * A Project's pull requests, each Thread's as an item on it (ADR 0076),
 * which the sidebar draws on that Thread's card. It follows `pulls.watch`,
 * so the engine reads GitHub for the Project while the window is up, one
 * reader however many follow it (decision 2); nothing here polls. Only for
 * an engine whose inbox does not say them (#4968).
 */
export const pullsWatch: Watch = { Watch: PullsWatch }

/**
 * A Project's pull requests, as its machine's inbox says them
 * (`calls.inbox`, #5294): the list whole as it changes, as `pulls.watch`
 * says it, and GitHub is read while the window holds that one stream.
 */
export const pullsInbox: Inboxed<Pulls> = {
  take: (view, piece) =>
    piece.type === "listed" ? (piece.list as unknown as Pulls) : view,
  Watch: PullsReport,
}

const NONE: Pulls = { pulls: [] }

/** It reports once the engine said its list. */
function PullsWatch(props: WatchProps) {
  const pulls = usePulls(props.engine, props.project)
  return pulls ? <PullsReport {...props} view={pulls} /> : null
}

/** Reports a Project's pull requests as items on its Threads, again as
 * either changes. */
function PullsReport({ project, report, view }: WatchProps & { view: Pulls }) {
  const select = useCallback(
    (lists: Lists) => threadsIn(lists[project] ?? []),
    [project]
  )
  const threads = useStore(items, select, sameData)
  const listed = useMemo(() => itemsOf(view, threads), [view, threads])
  useEffect(() => report({ listed }), [report, listed])
  return null
}

/** `project`'s pull requests, as `pulls.watch` says them on `engine`;
 * none before it said them, and none once it ended. */
function usePulls(
  engine: WatchProps["engine"],
  project: WatchProps["project"]
): Pulls | undefined {
  const [heard, setHeard] = useState<{
    engine: WatchProps["engine"]
    project: WatchProps["project"]
    pulls: Pulls
  }>()
  useEffect(() => {
    const hear = (pulls: Pulls) => setHeard({ engine, project, pulls })
    return engine.stream(project, "pulls.watch", {}, hear, () => hear(NONE))
  }, [engine, project])
  return heard?.engine === engine && heard.project === project
    ? heard.pulls
    : undefined
}
