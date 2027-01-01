/**
 * The Thread as a Pane (ADR 0091, decision 5): its kind, and what it gives
 * the Thread it holds. The Thread is `thread/Thread.tsx`.
 */
import { unreachedWords, usePlaced } from "@banda/core/react"
import { seenNamed, useStatus } from "@banda/ui/hooks/use-status"
import { ThreadMedia } from "./thread/ThreadMedia"
import { MarkdownShell } from "@banda/ui/components/markdown-code"
import { PaneLinks } from "@banda/ui/components/pane-links"
import { useMemo } from "react"
import { definePane, type PaneProps } from "@banda/ui/pane"
import { MessageSquareIcon, PlusIcon } from "lucide-react"
import { runLineOf } from "./thread/run-line"
import { draftsFolder, NEW } from "./thread/new-arc"
import { NEW_THREAD, threadArgs, type ThreadArgs } from "./thread/session"
import { Thread } from "./thread/Thread"

export const threadPane = definePane<ThreadArgs>({
  kind: "agents.task",
  name: "Task",
  // A Task's by its ID alone, named before it reads its own.
  title: (args) => args.title || (args.thread ? "New Task" : NEW),
  shows: (args) => args.thread,
  // A Task that is there, by its ID alone, as a link names it (ADR 0202).
  named: (thread) => threadArgs({ thread }),
  // The first run draws an Arc's draft once (#3892).
  draft: (args) => (args.arc && !args.thread ? "arc" : null),
  // A started Task is the same Pane whatever its header says now, as a
  // Show or an App's draft finds it; a new one is its args.
  identity: (args) => args.thread ?? args,
  // What opens beside it by a gesture is in its Copy (ADR 0145). It is
  // no detail beside the title: the card of its signs says it (#5839).
  copy: (args) => args.worksIn ?? null,
  // A new Task's args keep its draft's key once something is written in
  // it, and alone find it: on every device, though one has the words.
  unsent: (args) => !args.thread && args.draft !== undefined,
  // Words or a file keep the draft's key, and what its Person chose its own
  // arg or `kept`; a folder made for it may hold what a Pane beside it put
  // there.
  empty: (args) =>
    !args.thread &&
    !args.ask &&
    !args.scratch &&
    !args.kept &&
    !args.harness &&
    !args.wanted &&
    args.copy === undefined &&
    args.draft === undefined,
  // In No Project its folder is its own, made before its first message
  // where a terminal, the Diff or Files opens beside it.
  folder: (args, engine) => draftsFolder(engine, args),
  icon: MessageSquareIcon,
  // New's own, a Task's and an Arc's.
  iconOf: (args) => (args.thread ? undefined : PlusIcon),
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
  const { run, engine } = props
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
  const args = useMemo(() => threadArgs(props.args), [props.args])
  return (
    <ThreadMedia engine={engine} project={project} copy={worksIn} run={run}>
      <PaneLinks pane={props} project={project} whole>
        <MarkdownShell run={runLine}>
          <Thread {...props} args={args} project={project} />
        </MarkdownShell>
      </PaneLinks>
    </ThreadMedia>
  )
}
