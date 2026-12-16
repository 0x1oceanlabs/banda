/**
 * Thread details (ADR 0034, decision 4): a quiet card in the Thread Pane,
 * as T3 Code's, whose rows the modules give, git's now and `pulls`' after.
 * The Thread Pane draws the card, the Slot `thread.details` (`slots.ts`),
 * with the rows of the modules that run; each module draws its own.
 */
import {
  type ComponentProps,
  createContext,
  type ReactNode,
  useContext,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { ChevronRightIcon } from "lucide-react"
import { cn } from "../lib/utils"
import type { PaneState, Place } from "../pane"

export type DetailsProps = {
  engine: Engine
  project: ProjectId
  /** The Thread the card is in; none while a new one is written. */
  thread: string | null
  /** The Copy of its Project's folder the Thread works in, by its name
   * (ADR 0145); none for one in the folder. `engine` is then that Copy's
   * view (`Engine.in`), so a row reads the Copy, and a Pane a row opens
   * is given this to show it too. */
  copy?: string
  /** The Harness the Thread runs on, or a new one starts on: its id, and
   * what a sentence calls it (`Claude`); none when no Harness is on. */
  harness: { id: string; name: string } | null
  /** Opens a Pane beside the Thread, as the Thread's own links do. */
  open: (pane: PaneState, place?: Place) => void
  /** The part of a row a key asked the card to open, as Alt+Shift+G
   * the branch picker (`agents.task.details` with its `part`), until
   * the row says it is `opened`. */
  opening: string | null
  opened: () => void
}

/** How wide the card is, and the room it keeps from the Pane's edge. */
export const DETAILS_CARD = 280
export const DETAILS_GAP = 12
/** The messages' column, `max-w-3xl`. */
const MESSAGES = 768
/** How wide a Pane holds the card beside its centred messages: what a
 * Pane beside the Thread can take as wide too. */
export const DETAILS_WIDE = MESSAGES + 2 * (DETAILS_CARD + DETAILS_GAP)
/** What the card takes of the Pane's right, with the room round it. */
const BESIDE = DETAILS_CARD + 2 * DETAILS_GAP
/** How wide a Pane holds the card beside its messages at all (ADR 0163,
 * decision 5): narrower than {@link DETAILS_WIDE}, the messages move
 * left of the centre for it, and keep their width. */
export const DETAILS_BESIDE = MESSAGES + BESIDE + DETAILS_GAP
/** Where the messages' column starts while the card is beside it, as a
 * left margin: the centre while there is room, else as far left as
 * keeps the card off it. */
export const DETAILS_CHAT_LEFT = `max(0px, min((100% - ${MESSAGES}px) / 2, 100% - ${MESSAGES + BESIDE}px))`

/** Whether the section of the card a module draws in is open, and the way
 * to open or fold it: the card's, which keeps it. None in the old window,
 * whose sections have no head. */
export type SectionFold = {
  open: boolean
  turn: (open: boolean) => void
  /** What the card puts in the head of the section of this `name`: its ⋯
   * before the chevron, or, while `arranged`, what stands at its end. */
  tools?: (name: string) => ReactNode
  /** The Person puts the sections in order now: each is its head alone. */
  arranged?: boolean
}
export const SectionFold = createContext<SectionFold | null>(null)

/**
 * One section of the card, as a module fills it (#2742, rows 45 and 47):
 * a quiet head with its name, `sum`, its main fact, and a chevron, which
 * folds and opens what it holds; the chevron shows while it is folded, and
 * open only under the pointer or the focus, as the sidebar's. The card's
 * own ⋯ (`SectionFold.tools`) stands before it. One that
 * holds nothing says all in its sum and has no chevron. `asked`, it is
 * open for now, as a key asks for a row of it. In the old window it is
 * what it holds alone.
 */
export function DetailsSection({
  name,
  sum,
  asked = false,
  children,
}: {
  name: string
  sum?: ReactNode
  asked?: boolean
  children?: ReactNode
}) {
  const fold = useContext(SectionFold)
  if (!fold) return children
  const { arranged = false } = fold
  const open = !arranged && (fold.open || asked)
  const folds = !!children && !arranged
  const tools = fold.tools?.(name)
  const words = (
    <>
      <span className="shrink-0">{name}</span>
      <span className="ml-auto flex min-w-0 items-center gap-1.5 tabular-nums">
        {sum}
      </span>
      {/* The room ⋯ takes while it shows, so the sum moves aside for it. */}
      {tools && !arranged && (
        <span
          aria-hidden
          className={cn(
            "-ml-1.5 w-0 shrink-0 transition-[width,margin] duration-(--dur-fast) ease-(--ease) motion-reduce:transition-none",
            "group-hover/head:ml-0 group-hover/head:w-5 group-has-focus-visible/head:ml-0 group-has-focus-visible/head:w-5 group-has-data-popup-open/head:ml-0 group-has-data-popup-open/head:w-5"
          )}
        />
      )}
    </>
  )
  const look =
    "flex h-7 w-full min-w-0 items-center gap-1.5 rounded-control px-2 text-left text-meta text-muted-foreground"
  return (
    <>
      <div data-section-head="" className="group/head relative flex">
        {folds ? (
          <button
            type="button"
            aria-expanded={open}
            className={cn(
              look,
              "outline-none group-hover/head:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50",
              ROW_HOVER
            )}
            onClick={() => fold.turn(!open)}
          >
            {words}
            <ChevronRightIcon
              aria-hidden
              className={cn(
                "size-3 shrink-0 transition-[rotate,opacity] duration-(--dur-fast) ease-(--ease) motion-reduce:transition-none",
                open &&
                  "rotate-90 opacity-0 group-hover/head:opacity-100 group-has-focus-visible/head:opacity-100"
              )}
            />
          </button>
        ) : (
          <div className={look}>{words}</div>
        )}
        {tools && (
          <span
            data-section-tools=""
            className={
              arranged
                ? "flex shrink-0 items-center pr-1"
                : cn(
                    "absolute inset-y-0 flex items-center opacity-0 transition-opacity duration-(--dur-fast) group-hover/head:opacity-100 group-has-focus-visible/head:opacity-100 has-data-popup-open:opacity-100 motion-reduce:transition-none",
                    // Before the chevron, where the head has one.
                    folds ? "right-6.5" : "right-2"
                  )
            }
          >
            {tools}
          </span>
        )}
      </div>
      {open && children}
    </>
  )
}

/** A row's faint fill under the mouse; a row split in two, as the git
 * button and its `▾`, puts it on what holds both. */
export const ROW_HOVER = "hover:bg-black/[3.5%] dark:hover:bg-white/8"

/**
 * A row of the card, as T3 Code's: 32px, no fill at rest, a faint one
 * under the mouse; an icon, words and what goes at the end. A `button`
 * when it does something.
 */
export function DetailsRow({
  icon,
  end,
  leads,
  wrap = false,
  className,
  children,
  ...props
}: ComponentProps<"button"> & {
  icon?: ReactNode
  /** After the words, at the row's end. */
  end?: ReactNode
  /** What it leads to, in a word, shown under the pointer or the focus:
   * "Diff", "Open". Its `title` says it to a screen reader. */
  leads?: string
  /** Its words go on to a second line rather than be cut short. */
  wrap?: boolean
}) {
  const inner = (
    <>
      {icon && (
        <span className="flex size-4 shrink-0 items-center justify-center text-muted-foreground [&_svg]:size-4">
          {icon}
        </span>
      )}
      <span
        className={cn(
          "min-w-0 flex-1 text-left",
          wrap ? "whitespace-normal" : "truncate"
        )}
      >
        {children}
      </span>
      {leads && (
        <span
          aria-hidden
          className="shrink-0 text-meta text-muted-foreground opacity-0 transition-opacity duration-(--dur-fast) group-hover/row:opacity-100 group-focus-visible/row:opacity-100 motion-reduce:transition-none"
        >
          {leads}
        </span>
      )}
      {end && <span className="flex shrink-0 items-center gap-1.5">{end}</span>}
    </>
  )
  const look = cn(
    "flex w-full min-w-0 items-center gap-2 rounded-control px-2 text-ui font-medium text-foreground/80",
    wrap ? "min-h-8 py-1.5" : "h-8"
  )
  if (!props.onClick) return <div className={cn(look, className)}>{inner}</div>
  return (
    <button
      type="button"
      className={cn(
        look,
        "group/row outline-none focus-visible:ring-2 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50",
        ROW_HOVER,
        className
      )}
      {...props}
    >
      {inner}
    </button>
  )
}
