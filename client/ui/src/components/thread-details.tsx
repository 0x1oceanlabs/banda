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
  /** The card is an Arc's desk: a row that only offers to set something
   * up, and says nothing of the Arc's work, is not drawn there. */
  arc?: boolean
}

/** How wide the card is, and the room it keeps from the Pane's edge. */
export const DETAILS_CARD = 280
export const DETAILS_GAP = 12
/** The messages' column, `max-w-3xl`. */
const MESSAGES = 768
/** From the left edge of the card to the Pane's right edge. */
export const DETAILS_SPACE = DETAILS_CARD + DETAILS_GAP
/** A Pane as wide as the messages with room for a card on either side. */
export const DETAILS_WIDE = MESSAGES + 2 * DETAILS_SPACE
/** The card fits beside the messages once there is a gap on each side
 * of their column (ADR 0163, decision 5). */
export const DETAILS_BESIDE = MESSAGES + DETAILS_SPACE + 2 * DETAILS_GAP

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
  act,
  children,
}: {
  name: string
  sum?: ReactNode
  asked?: boolean
  /** A button of the section's own at its head's end, after all else,
   * as "All 5 ›" of an Arc's "On it" (#5716). */
  act?: ReactNode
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
      {tools && !arranged && <span aria-hidden data-section-room="" />}
    </>
  )
  const look =
    "flex h-7 w-full min-w-0 items-center gap-1.5 rounded-control px-2 text-left text-meta text-muted-foreground"
  return (
    <>
      <div data-section-head="" className="group/head flex items-center">
        <div className="relative flex min-w-0 flex-1">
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
                data-section-chevron={open ? "open" : ""}
                className={cn(
                  "size-3 shrink-0 transition-[rotate,opacity] duration-(--dur-fast) ease-(--ease) motion-reduce:transition-none",
                  open && "rotate-90 opacity-(--section-tools)"
                )}
              />
            </button>
          ) : (
            <div className={look}>
              {words}
              {/* The chevron's room, so every sum ends on one line. */}
              {!arranged && <span aria-hidden className="size-3 shrink-0" />}
            </div>
          )}
          {tools && (
            <span
              data-section-tools={arranged ? "stay" : "come"}
              className={cn(
                "flex items-center",
                arranged
                  ? "shrink-0 pr-1"
                  : // Before the chevron, or its room.
                    "absolute inset-y-0 right-6.5"
              )}
            >
              {tools}
            </span>
          )}
        </div>
        {!arranged && act}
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
