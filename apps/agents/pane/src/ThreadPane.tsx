/**
 * The Thread as a Pane (ADR 0091, decision 5): its kind, and what it gives
 * the Thread it holds. The Thread is `thread/Thread.tsx`.
 */
import { cardOf, useLinkClaims } from "@banda/ui/lib/claims"
import { unreachedWords, usePlaced } from "@banda/core/react"
import { seenNamed, useStatus } from "@banda/ui/hooks/use-status"
import { ThreadMedia } from "./thread/ThreadMedia"
import { MarkdownShell } from "@banda/ui/components/markdown-code"
import { MarkdownLinks } from "@banda/ui/components/markdown-link"
import { useCallback, useMemo } from "react"
import { definePane, type PaneProps } from "@banda/ui/pane"
import { MessageSquareIcon } from "lucide-react"
import { runLineOf } from "./thread/run-line"
import { NEW_THREAD, type ThreadArgs } from "./thread/session"
import { linksOf } from "./thread/links"
import { Thread } from "./thread/Thread"

export const threadPane = definePane<ThreadArgs>({
  kind: "agents.task",
  name: "Task",
  title: (args) => args.title || "New Task",
  // The Copy it works in, after its title (ADR 0145, decision 10).
  detail: (args) => args.worksIn ?? null,
  shows: (args) => args.thread,
  // What opens beside it by a gesture is in its Copy (ADR 0145).
  copy: (args) => args.worksIn ?? null,
  icon: MessageSquareIcon,
  // No line under it: the messages fade out under it (ADR 0031).
  header: "bare",
  start: NEW_THREAD,
  // On its Project's workspace, with the Project's other Agents (ADR
  // 0065): in which Flow is the Tiling's to say, by its own file (ADR
  // 0127, decision 4), so it is said whatever the Flow.
  home: () => true,
  // A Group from its opening, for what its Agent opens (ADR 0065).
  grouped: true,
  // Another host's Thread opens too, on that host's engine (ADR 0081).
  elsewhere: true,
  Pane: ThreadPane,
})

function ThreadPane(props: PaneProps<ThreadArgs>) {
  const project = props.args.scratch ?? props.project
  const { run, runs, engine } = props
  // The machine that has its Project, as Send reads it (ADR 0095,
  // decision 7): on another (ADR 0081), its media come from that machine
  // and its links go through the router to this device (ADR 0106, law 2).
  const { host, shown } = usePlaced(project, props.args.host)
  const { state: status } = useStatus(engine)
  const away =
    host === undefined
      ? undefined
      : unreachedWords(host, shown, status, seenNamed)
  // A reply's Run (ADR 0063, decision 6), kept as it is while the Thread
  // streams, so its code blocks draw again only when it changes.
  const { worksIn } = props.args
  const runLine = useMemo(
    () => runLineOf(run, project, host, away, worksIn),
    [run, project, host, away, worksIn]
  )
  const claims = useLinkClaims()
  const links = useMemo(
    () => linksOf({ run, runs }, project, claims),
    [run, runs, project, claims]
  )
  const card = useCallback(
    // No card where no click would open it: nothing runs actions here.
    (address: string) =>
      run ? cardOf(claims, address, project, engine, runs) : null,
    [claims, project, engine, run, runs]
  )
  return (
    <ThreadMedia engine={engine} project={project}>
      <MarkdownLinks open={links.open} hint={links.title} card={card}>
        <MarkdownShell run={runLine}>
          <Thread {...props} project={project} />
        </MarkdownShell>
      </MarkdownLinks>
    </ThreadMedia>
  )
}
