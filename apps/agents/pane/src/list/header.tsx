/**
 * What Threads shows of a Thread in the Tiling's Slot `pane.header` (ADR
 * 0062, decision 17): its Mark in its look (ADR 0099, decision 12), and
 * at work what its Agent does, in its Pane's header in the icon's place,
 * faint while it rests; and on its tile in the Overview, at a size to
 * read, with what it asks while it calls, unless it rests and does not
 * call; and at the end of its head in the new window's card, how it
 * stands and since when, in quiet words, "Done 9m" (#2742, row 36). The
 * Slot gives the Pane alone: Threads finds the Thread its Pane shows in
 * what it lists itself (#943).
 */
import { useHere } from "@banda/core/react"
import { ArcOrb } from "@banda/ui/components/arc-orb"
import { ThreadMark, works } from "@banda/ui/components/banda-mark"
import { useNamedByTab } from "@banda/ui/components/pane-header"
import { useItem } from "@banda/ui/hooks/use-item"
import { useMinute, useNow } from "@banda/ui/hooks/use-now"
import type { Listed, PaneState } from "@banda/ui/pane"
import type { Filler, HeaderProps } from "@banda/ui/slots"
import { headOf } from "@banda/ui/lib/stand-words"
import { short } from "@banda/ui/lib/words"
import { headerLookOf } from "@banda/ui/status"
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
  const next = useHere((here) => here.next === true)
  // As a tab beside another Task its head has no such words (`end`).
  const tab = useNamedByTab()
  if (!thread) return null
  const look = headerLookOf(thread, now)
  const rests = look.look === "rest"
  // In the new window an Arc is known by its orb, as in the sidebar
  // (#2742, row 67), its Mark beside it only while it says what the
  // head's words do not: at work, put off, waiting, archived.
  const arc = next && thread.arc !== undefined
  switch (props.at) {
    case "start":
      return (
        <>
          {arc && <ArcOrb dim={Boolean(thread.away)} />}
          {(!arc || tab || works(thread.mark) || !headOf(thread, now)) && (
            <ThreadMark
              listed={thread}
              {...look}
              className={rests ? "opacity-40" : undefined}
            />
          )}
        </>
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
 * each minute begins, as the card is, so the two never differ. An Arc's
 * is followed by the way to the Tasks it leads (row 69). */
function ThreadStands(props: HeaderProps) {
  const listed = useItem(props.project, threadOf(props.pane))
  const now = useMinute()
  if (!isThread(listed)) return null
  const says = headOf(listed, now)
  return (
    <>
      {says && (
        <span className="shrink-0 text-meta text-muted-foreground">
          {says.word} {short(says.since, now)}
        </span>
      )}
      {listed.arc && <LedButton project={props.project} arc={listed} />}
    </>
  )
}

/** A Thread's Mark, on its Pane's header and its tile in the Overview. */
export const threadHeader: Filler<"pane.header"> = {
  id: "agents.mark",
  slot: "pane.header",
  Fill: (props) =>
    props.at === "end" ? (
      <ThreadStands {...props} />
    ) : (
      <ThreadHeader {...props} />
    ),
}
