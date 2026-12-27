/**
 * What Threads shows of a Thread in the Tiling's Slot `pane.header` (ADR
 * 0062, decision 17): its Mark in its look (ADR 0099, decision 12), and
 * at work what its Agent does, in its Pane's header in the icon's place,
 * faint while it rests; and on its tile in the Overview, at a size to
 * read, with what it asks while it calls, unless it rests and does not
 * call; and at the end of its head in the new window's card, how it
 * stands and since when, in quiet words, "Done 9m" (#2742, row 36). An
 * Arc's head there is its face: its Mark larger, and under its name one
 * line of words for how it stands, in place of those (#5597). The
 * Slot gives the Pane alone: Threads finds the Thread its Pane shows in
 * what it lists itself (#943).
 */
import type { ProjectId } from "@banda/contract"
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
import { LedButton } from "../thread/LedPane"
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
  // An Arc's Mark is also its face. It keeps its eyes while idle.
  const arc = thread.arc !== undefined
  const look = arc ? lookOf(thread, now) : headerLookOf(thread, now)
  const rests = look.look === "rest"
  switch (props.at) {
    case "start":
      return (
        <ThreadMark
          listed={thread}
          {...look}
          current={arc}
          className={cn(
            (rests || (arc && thread.away)) && "opacity-40",
            arc && "in-data-[form=lead]:size-8.5"
          )}
        />
      )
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

/** How a Thread stands and since when, at the end of its head in the
 * card: its card's word and its card's time (`headOf`), drawn again as
 * each minute begins, as the card is, so the two never differ. An Arc
 * says it under its name, and has the way to the Tasks it leads (row 69)
 * here. */
function ThreadStands(props: HeaderProps) {
  const listed = useItem(props.project, threadOf(props.pane))
  const now = useMinute()
  if (!isThread(listed)) return null
  if (listed.arc) return <LedButton project={props.project} arc={listed} />
  const says = headOf(listed, now)
  return (
    says && (
      <span className="shrink-0 text-meta text-muted-foreground">
        {says.word} {short(says.since, now)}
      </span>
    )
  )
}

/** The line under an Arc's name in the card's head (`headWords`). */
function ArcSays({ project, pane }: HeaderProps) {
  const listed = useItem(project, threadOf(pane))
  return isThread(listed) && listed.arc ? (
    <Says project={project} arc={listed} />
  ) : null
}

function Says({ project, arc }: { project: ProjectId; arc: Listed }) {
  const now = useMinute()
  const { look } = lookOf(arc, now)
  const does = useHeldDoes(works(look) ? doesOf(arc) : undefined)
  const away = useAway(project, arc.host)
  return (
    <p
      data-under=""
      data-asks={(look === "asking" && !arc.away) || undefined}
      className="truncate text-meta text-muted-foreground data-asks:text-attention"
    >
      {headWords(arc, now, { does, since: away?.since })}
    </p>
  )
}

/** A Thread's Mark, on its Pane's header and its tile in the Overview. */
export const threadHeader: Filler<"pane.header"> = {
  id: "agents.mark",
  slot: "pane.header",
  Fill: (props) => {
    switch (props.at) {
      case "end":
        return <ThreadStands {...props} />
      case "under":
        return <ArcSays {...props} />
      default:
        return <ThreadHeader {...props} />
    }
  },
}
