/**
 * A Task's side chat, a Pane in its Task's Group (ADR 0209): a Thread as
 * any other, drawn by the Task's own Pane, which knows the Task up to
 * where it was opened and which the Task hears nothing of. Its kind is its
 * own, so no list, call or count takes it for a Task.
 */
import { MessagesSquareIcon } from "lucide-react"
import { definePane, paneOf, type PaneProps } from "@banda/ui/pane"
import { threadPane } from "../ThreadPane"
import { type ThreadArgs, threadArgs } from "./session"

/** What its Pane keeps: its Thread, and what its Harness is called by. */
export type SideArgs = { thread: string; harness?: string }

const NAME = "Side chat"

export const sidePane = definePane<SideArgs>({
  // A literal, which the window's kind checker reads.
  kind: "agents.side",
  name: NAME,
  title: () => NAME,
  icon: MessagesSquareIcon,
  header: "bare",
  // As its Task's Pane, whose engine it asks (ADR 0081).
  elsewhere: true,
  identity: (args) => args.thread,
  // Follow the Group only when this Thread actually left with it.
  moved: (args, wentAlong) => (wentAlong?.(args.thread) ? args : undefined),
  shows: (args) => args.thread,
  named: (thread) => ({ thread }),
  Pane: SidePane,
})

function SidePane({ args, open, ...props }: PaneProps<SideArgs>) {
  const Chat = threadPane.Pane
  return (
    <Chat
      {...props}
      args={threadArgs(args)}
      open={open}
      update={(next: ThreadArgs) => {
        // Another Thread, as a fork of this one, is a Task: it opens as
        // one, and this one stays.
        if (next.thread !== args.thread) open(paneOf(threadPane, next), "group")
      }}
    />
  )
}
