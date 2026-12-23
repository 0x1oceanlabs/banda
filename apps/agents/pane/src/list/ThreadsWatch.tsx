import { useEffect, useMemo, useState } from "react"
import { useLive } from "@banda/ui/hooks/use-live"
import type { ThreadList } from "@banda/contract/agents"
import type { Inboxed, Watch, WatchProps } from "@banda/ui/pane"
import { harnessName, useHarnesses } from "../harnesses"
import {
  type Doings,
  hearDoing,
  leftOf,
  threadsSource,
  withDoing,
} from "./list"
import { type InboxView, takeInbox } from "./inbox"
import { listedOf } from "./rows"
import { settle, shown, useSending } from "./sent"

/**
 * Each of a Project's Threads as the sidebar lists it, from which the
 * window reads what calls its Person, for the bar's mark, and tells them
 * of it (ADR 0011): one list for all, followed whether the sidebar
 * shows or not, so they never disagree. Its marks are its host's, with
 * what the Person sent there shown until the list hears it (ADR 0096).
 * What each Thread at work does comes from its host as it changes (ADR
 * 0099, decision 11).
 */
export const threadsWatch: Watch = {
  Watch: ThreadsWatch,
}

function ThreadsWatch({ engine, project, host, report }: WatchProps) {
  const source = useMemo(
    () => threadsSource(engine, project),
    [engine, project]
  )
  const live = useLive(engine, project, source)
  const doings = useDoings(engine, project)
  return (
    <ThreadsReport
      engine={engine}
      project={project}
      report={report}
      list={live.state === "ready" ? live.view : undefined}
      doings={doings}
      // Another machine that refuses its list has no Task to show here.
      refused={host !== undefined && live.state === "refused"}
    />
  )
}

/**
 * Each of a Project's Threads as its machine's inbox says them (P4-5b):
 * the same list, with no read of its own.
 */
export const threadsInbox: Inboxed<InboxView> = {
  take: takeInbox,
  // Every inbox says the agents' lists, as it said them first (b1).
  always: true,
  Watch: function ThreadsInbox({
    engine,
    project,
    report,
    view,
  }: WatchProps & { view: InboxView }) {
    return (
      <ThreadsReport
        engine={engine}
        project={project}
        report={report}
        list={view.list}
        doings={view.doings}
        refused={false}
      />
    )
  },
}

/** What a Project's Threads report, once its list is read. */
function ThreadsReport({
  engine,
  project,
  report,
  list,
  doings,
  refused,
}: Omit<WatchProps, "host"> & {
  list: ThreadList | undefined
  doings: Doings | undefined
  refused: boolean
}) {
  const harnesses = useHarnesses(engine)
  const sending = useSending(engine)
  useEffect(() => {
    if (list) settle(engine, list)
  }, [engine, list, sending])
  // What each Thread does is merged on its own, as the list read never
  // holds what the stream said since, so each merge makes its Threads at
  // work anew: only the list or the stream merges again, never a mark sent
  // in another Project.
  const merged = useMemo(
    () => list && withDoing(list.tasks, doings),
    [list, doings]
  )
  // The same Threads while nothing sent shows on them, so no row is
  // listed again as a mark of another Project's comes and goes.
  const threads = useMemo(
    () => merged && shown(merged, sending),
    [merged, sending]
  )
  const listed = useMemo(
    () =>
      threads?.map((thread) =>
        listedOf(
          thread,
          thread.harness && harnessName(harnesses, thread.harness),
          project
        )
      ),
    [threads, harnesses, project]
  )
  // It reports once it read its list: what calls then already was. Its
  // Arcs' sum goes as its engine said it (ADR 0187, decision 8); one
  // from before says none.
  const left = list && leftOf(list)
  const arcs = list?.arcs?.unread
  useEffect(() => {
    if (refused) report({ listed: [] })
    else if (listed)
      report({
        listed,
        ...(left && { left }),
        ...(arcs !== undefined && { arcs }),
      })
  }, [report, refused, listed, left, arcs])
  return null
}

/**
 * What `project`'s Threads at work do, as `agents.doing` says it on
 * `engine`: this machine's, or another host's own session, so its stream
 * comes from the machine it runs on (ADR 0081, decision 4). None before it
 * says anything, and again for another engine or Project.
 */
export function useDoings(
  engine: WatchProps["engine"] | undefined,
  project: WatchProps["project"]
): Doings | undefined {
  // An Arc can stop listening and return to the same engine. Only the
  // new subscription's first piece may say what it does now.
  const source = useMemo(() => engine && { engine, project }, [engine, project])
  const [heard, setHeard] = useState<{
    source: typeof source
    doings: Doings
  }>()
  useEffect(
    () =>
      source &&
      hearDoing(source.engine, source.project, (doings) =>
        setHeard({ source, doings })
      ),
    [source]
  )
  return heard && heard.source === source ? heard.doings : undefined
}
