/** The line over the composer (ADR 0199, 0210). It takes the Person to
 * a Question in the chat. Only several need a menu. */
import { useCallback, useRef, useState } from "react"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { useMinute } from "@banda/ui/hooks/use-now"
import { watchWidth } from "@banda/ui/hooks/use-wider-than"
import { short } from "@banda/ui/lib/words"
import {
  ArrowDownIcon,
  ArrowUpIcon,
  ChevronUpIcon,
  CornerRightUpIcon,
} from "lucide-react"
import { AskMark } from "./AskMark"

/** A Question that waits, as the line says it. */
export type Waits = {
  id: string
  /** Who asks, "Claude" or a sub-agent's label; none for an App, whose
   * words say it. */
  who?: string
  words: string
  /** When it was asked; none for a step of a Plan that waits. */
  at?: number
}

type Props = {
  /** The Thread's Questions first, then those it points at. At least one. */
  waits: readonly Waits[]
  inView: (id: string) => boolean
  onGo: (id: string) => void
  /** An Arc's: all that waits for its Person (`forYou`), led Tasks'
   * Questions and its Plan's steps among them, so it says "For you". */
  forYou?: boolean
  /** Its box, by which the chat knows the room it takes. */
  ref?: React.Ref<HTMLDivElement>
}

export function AskBar(props: Props) {
  const { waits, onGo, forYou = false, ref } = props
  const [first] = waits
  const many = waits.length > 1
  const line = (
    <button
      type="button"
      onClick={many ? undefined : () => onGo(first.id)}
      title={first.who ? `${first.who}: ${first.words}` : first.words}
      // The box's own height and corner, and its two columns (#5716): the
      // sign's middle at 22 px from the edge, the words at 46.
      className="group flex h-11 w-full min-w-0 items-center gap-3 rounded-card bg-block pr-3 pl-3.5 text-left inset-ring inset-ring-foreground/10 outline-none hover:bg-foreground/5 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset in-data-[dock=tile]:rounded-tile data-popup-open:bg-foreground/5"
    >
      <span className="flex shrink-0 items-center gap-4 text-meta text-muted-foreground">
        <AskMark />
        <span data-ask-says="">
          {many ? (
            <>
              {waits.length}
              <span className="@max-md:sr-only">
                {forYou ? " for you" : " questions"}
              </span>
            </>
          ) : forYou ? (
            "For you"
          ) : (
            "Question"
          )}
        </span>
      </span>
      <span className="min-w-0 flex-1 truncate text-ui">{first.words}</span>
      {many ? (
        <ChevronUpIcon className="size-4 shrink-0 text-muted-foreground transition-transform duration-(--dur-fast) group-data-popup-open:rotate-180 motion-reduce:transition-none" />
      ) : (
        <CornerRightUpIcon className="size-4 shrink-0 text-muted-foreground" />
      )}
    </button>
  )
  return (
    <div
      ref={ref}
      role="group"
      aria-label={forYou ? "Waiting for you" : "Questions that wait"}
      className="@container shrink-0"
    >
      {many ? (
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger render={line} />
          <DropdownMenuContent
            aria-label={forYou ? "For you" : "Open questions"}
            side="top"
            sideOffset={6}
            className="flex w-(--anchor-width) flex-col overflow-hidden"
          >
            <QuestionList {...props} />
          </DropdownMenuContent>
        </DropdownMenu>
      ) : (
        line
      )}
    </div>
  )
}

/** Keep the heading and the way to more rows in view. Measure actual
 * rows, as a long title can wrap and the room above the line varies. */
function QuestionList({ waits, inView, onGo, forYou }: Props) {
  const now = useMinute()
  const rows = useRef<HTMLDivElement>(null)
  const [below, setBelow] = useState<number>()
  const measure = useCallback((fit = false) => {
    const view = rows.current
    if (!view) return
    // On opening and reflow, fit whole rows up to the CSS limit. A
    // Question taller than the space can still be read by scrolling.
    if (fit) view.style.height = ""
    const items = view.firstElementChild!.children
    const top = view.scrollTop
    const end = top + view.clientHeight
    for (let i = 0; i < items.length; i++) {
      const row = items[i] as HTMLElement
      if (row.offsetTop + row.offsetHeight <= end + 1) continue
      const room = row.offsetTop - top
      if (fit && room > 0) view.style.height = `${room}px`
      setBelow(items.length - i)
      return
    }
    setBelow(top > 0 ? 0 : undefined)
  }, [])
  const watch = useCallback(
    (content: HTMLDivElement) => {
      const resize = watchWidth(content, () =>
        measure(!rows.current?.scrollTop)
      )
      const space = watchWidth(content.parentElement!, () => measure())
      return () => {
        resize()
        space()
      }
    },
    [measure]
  )
  const page = () => {
    const view = rows.current!
    if (below) {
      // Page from the first unread row, even if its title wrapped.
      const items = view.firstElementChild!.children
      const next = items[items.length - below]
      if (!(next instanceof HTMLElement) || next.offsetTop <= view.scrollTop) {
        view.scrollTop += view.clientHeight
        return
      }
      view.scrollTop = next.offsetTop
    } else view.scrollTop = 0
    measure(true)
  }
  return (
    <>
      <div className="flex shrink-0 items-center justify-between px-2.5 py-1.5 text-meta">
        <span className="font-semibold">
          {forYou ? "For you" : "Open questions"}
        </span>
        {waits.every(
          (one, i) => !i || (waits[i - 1].at ?? 0) <= (one.at ?? Infinity)
        ) && <span className="text-muted-foreground">Oldest first</span>}
      </div>
      <div
        ref={rows}
        onScroll={() => measure()}
        className="relative max-h-56 overflow-y-auto overscroll-contain"
      >
        <div ref={watch}>
          {waits.map(({ id, who, words, at }) => (
            <DropdownMenuItem
              key={id}
              label={words}
              onClick={() => onGo(id)}
              className="gap-2.5 px-2.5 py-2"
            >
              <AskMark />
              <span className="min-w-0 flex-1">
                <span className="block font-medium wrap-anywhere">{words}</span>
                <span className="mt-0.5 block truncate text-meta text-muted-foreground">
                  {[who, at !== undefined && short(at, now)]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </span>
              {inView(id) ? (
                <span className="shrink-0 text-meta text-muted-foreground">
                  In view
                </span>
              ) : (
                <CornerRightUpIcon className="size-3.5" />
              )}
            </DropdownMenuItem>
          ))}
        </div>
      </div>
      {below !== undefined && (
        <DropdownMenuItem
          closeOnClick={false}
          className="shrink-0 justify-center border-t text-meta text-muted-foreground"
          onClick={page}
        >
          {below ? (
            <>
              <ArrowDownIcon className="size-3.5" />
              {below} more
            </>
          ) : (
            <>
              <ArrowUpIcon className="size-3.5" />
              Back to top
            </>
          )}
        </DropdownMenuItem>
      )}
    </>
  )
}
