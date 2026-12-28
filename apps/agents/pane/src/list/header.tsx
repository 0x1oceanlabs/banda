/**
 * What Threads shows of a Thread in the Tiling's Slot `pane.header` (ADR
 * 0062, decision 17): its Mark in its look (ADR 0099, decision 12), and
 * at work what its Agent does, in its Pane's header in the icon's place,
 * faint while it rests; and on its tile in the Overview, at a size to
 * read, with what it asks while it calls, unless it rests and does not
 * call. In the new window's card its head is one line, a Task's as an
 * Arc's (#5716): the Mark in a place of 24, an Arc's face at 24, which
 * says how it stands in words under the pointer, where the head had
 * "Done 9m" and an Arc's line of words. The
 * Slot gives the Pane alone: Threads finds the Thread its Pane shows in
 * what it lists itself (#943).
 */
import type { ProjectId } from "@banda/contract"
import type { ReactNode } from "react"
import { ThreadMark, works } from "@banda/ui/components/banda-mark"
import { useHeldDoes } from "@banda/ui/hooks/use-held-does"
import { useItem } from "@banda/ui/hooks/use-item"
import { useMinute, useNow } from "@banda/ui/hooks/use-now"
import type { Listed, PaneState } from "@banda/ui/pane"
import type { Filler, HeaderProps } from "@banda/ui/slots"
import { headOf } from "@banda/ui/lib/stand-words"
import { cn } from "@banda/ui/lib/utils"
import { short } from "@banda/ui/lib/words"
import { doesOf, headerLookOf, lookOf } from "@banda/ui/status"
import { headWords } from "../thread/arc-words"
import { useAway } from "../thread/ArcAway"
import type { ThreadArgs } from "../thread/session"
import { LedOpens } from "../thread/LedPane"
import { threadPane } from "../ThreadPane"

/** The Thread `pane` shows, if it is a Thread's Pane and its Thread has
 * started. */
const threadOf = (pane: PaneState): string | null =>
  pane.kind === threadPane.kind
    ? (threadPane.shows?.(pane.args as ThreadArgs) ?? null)
    : null

/** Whether `listed` is a Thread: Threads shows only its own Items. */
const isThread = (listed: Listed | undefined): listed is Listed =>
  listed?.pane.kind === threadPane.kind

function ThreadHeader(props: HeaderProps) {
  // As Threads lists it; none where the window gives no Items, as a
  // popped-out Pane's window does not.
  const listed = useItem(props.project, threadOf(props.pane))
  const thread = isThread(listed) ? listed : undefined
  const later = thread?.later
  // It looks again as a Later's time may come, and at work, as its Agent
  // may say nothing for long enough to show it stuck.
  const now = useNow(
    30_000,
    (later?.until !== undefined && !later.woke) ||
      (thread !== undefined && works(thread.mark))
  )
  if (!thread) return null
  const arc = thread.arc !== undefined
  // On its tile in the Overview it is faint while it rests; in a head
  // its Mark says how it stands, as its row of the list does (#5716).
  const look =
    props.at === "overview" ? headerLookOf(thread, now) : lookOf(thread, now)
  const rests = look.look === "rest"
  switch (props.at) {
    case "start":
      return (
        <HeadMark project={props.project} thread={thread}>
          <ThreadMark
            listed={thread}
            {...look}
            current={arc}
            className={cn(
              arc ? "size-6" : "size-4",
              arc && thread.away && "opacity-40"
            )}
          />
        </HeadMark>
      )
    case "tab":
      return <ThreadMark listed={thread} {...look} className="size-4" />
    case "overview":
      if (!props.calling && rests) return null
      return (
        <>
          <ThreadMark listed={thread} {...look} className="size-3.5" />
          {props.calling && thread.calls && (
            <span className="min-w-0 truncate">{thread.calls}</span>
          )}
        </>
      )
    default:
      return null
  }
}

/** The Mark's place in a head, 24 px, with how its Thread stands in
 * words under the pointer: its card's word and time (`headOf`), an Arc's
 * own words (`headWords`). An Arc's is marked, as its head has no
 * Project's sign. */
function HeadMark({
  project,
  thread,
  children,
}: {
  project: ProjectId
  thread: Listed
  children: ReactNode
}) {
  const now = useMinute()
  const arc = thread.arc !== undefined
  const { look } = lookOf(thread, now)
  const does = useHeldDoes(arc && works(look) ? doesOf(thread) : undefined)
  const away = useAway(project, arc ? thread.host : undefined)
  const says = headOf(thread, now)
  const words = arc
    ? headWords(thread, now, { does, since: away?.since })
    : says && `${says.word} ${short(says.since, now)}`
  return (
    <span
      data-head-mark={arc ? "arc" : ""}
      title={words || undefined}
      className="-ml-1 grid size-6 shrink-0 place-items-center"
    >
      {children}
    </span>
  )
}

/** At the end of an Arc's head nothing shows; the Tasks it leads open by
 * themselves once (`LedOpens`), and from its desk after. */
function ThreadEnd(props: HeaderProps) {
  const listed = useItem(props.project, threadOf(props.pane))
  if (!isThread(listed) || !listed.arc) return null
  return <LedOpens project={props.project} arc={listed} />
}

/** A Thread's Mark, on its Pane's header and its tile in the Overview. */
export const threadHeader: Filler<"pane.header"> = {
  id: "agents.mark",
  slot: "pane.header",
  Fill: (props) => {
    switch (props.at) {
      case "end":
        return <ThreadEnd {...props} />
      default:
        return <ThreadHeader {...props} />
    }
  },
}
