import type { ReactNode } from "react"
import { Maximize2Icon, PanelRightIcon } from "lucide-react"
import { Button } from "./button"

/** The Quick Look button of the block that last asked Quick Look to
 * show it, and when: the window takes it as it shows what was asked
 * (`takeLooked`), so ← and → step from it (#3654). */
let asked: { opener: HTMLElement; at: number } | null = null

/** How long an ask waits for Quick Look to show it: one whose open came
 * to nothing, as a file gone, opened nothing, and steps from no block. */
const ASK_WAITS_MS = 10_000

/** Quick Look was asked for by `opener`, a block's `data-quick-look`
 * button. */
export function lookedFrom(opener: HTMLElement | null): void {
  asked = opener && { opener, at: performance.now() }
}

/** The block that asked for what Quick Look shows now, taken once by the
 * window as it shows it; none when it was asked by another road, as Files'
 * tree or an Agent. */
export function takeLooked(): HTMLElement | null {
  const was = asked
  asked = null
  return was && performance.now() - was.at < ASK_WAITS_MS ? was.opener : null
}

/**
 * Steps Quick Look from `from`, the block it shows, to the one `by` before
 * or after in its group, in drawing order: images, tables, diagrams and
 * Visuals, each opened as its own Quick Look button opens it, so each
 * keeps its own road (#3654). Whether a block opened what Quick Look
 * shows: then the key was a step, even at the first or the last.
 */
export function stepLook(from: HTMLElement | null, by: 1 | -1): boolean {
  if (!from?.isConnected) return false
  const blocks = blocksBeside(from)
  const at = blocks.indexOf(from)
  const beyond = by > 0 ? blocks.slice(at + 1) : blocks.slice(0, at).reverse()
  const next = beyond.find(shown)
  if (next) {
    // The keys go on from it, where they were on the one before: Space on
    // it closes, Tab from it goes on.
    if (from.ownerDocument.activeElement === from)
      next.focus({ preventScroll: true })
    next.scrollIntoView({ block: "nearest" })
    next.click()
  }
  return true
}

/** Where `from`, the block Quick Look shows, stands in its group,
 * from 1, as "2 / 3" says it; none when no block opened it. */
export function lookPlace(
  from: HTMLElement | null
): { at: number; of: number } | null {
  if (!from?.isConnected) return null
  const blocks = blocksBeside(from).filter(shown)
  const at = blocks.indexOf(from)
  return at < 0 ? null : { at: at + 1, of: blocks.length }
}

/** A tile's blocks step together unless a part of it, such as a draft,
 * forms its own group. Keep that group out of the surrounding one too. */
const groupOf = (block: HTMLElement) =>
  block.closest("[data-quick-look-group], [data-tile], [data-peek]")

function blocksBeside(from: HTMLElement) {
  const group = groupOf(from)
  if (!group) return []
  return [...group.querySelectorAll<HTMLElement>("[data-quick-look]")].filter(
    (block) => groupOf(block) === group
  )
}

const shown = (block: HTMLElement) => block.checkVisibility?.() ?? true

/** An act of a block of a reply is muted, and takes the text's colour
 * under the pointer alone, as the ghost button does (#5915). */
export const BLOCK_ACT = "text-muted-foreground"

/**
 * The two ways a block of a reply opens larger (ADR 0193): Quick Look,
 * over the desk, and Open as Pane, kept beside. A table, a diagram, a
 * Visual and a picture show them above themselves, always; a picture with
 * no Pane of its own has Quick Look alone (`keeps`).
 */
export function LookButtons({
  open,
  keeps = true,
}: {
  open: (keep?: boolean) => void
  keeps?: boolean
}) {
  return (
    <>
      <Button
        data-quick-look=""
        variant="ghost"
        size="icon-xs"
        className={BLOCK_ACT}
        aria-label="Quick Look"
        title="Quick Look · Space"
        onClick={(event) => {
          lookedFrom(event.currentTarget)
          open()
        }}
      >
        <Maximize2Icon />
      </Button>
      {keeps && (
        <Button
          variant="ghost"
          size="icon-xs"
          className={BLOCK_ACT}
          aria-label="Open as Pane"
          title="Open as Pane"
          onClick={() => open(true)}
        >
          <PanelRightIcon />
        </Button>
      )}
    </>
  )
}

/**
 * An act on what a tile's header names, as Quick Look's Open and a block's
 * Save: its icon, and over the whole window (`data-whole`, #3671) its name
 * beside it too, where the window is wide enough.
 */
export function LookAct({
  name,
  title,
  icon,
  onClick,
}: {
  name: string
  title: string
  icon: ReactNode
  onClick: () => void
}) {
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={name}
      title={title}
      className="text-meta in-data-whole:h-7 in-data-whole:w-auto in-data-whole:gap-1 in-data-whole:bg-muted in-data-whole:px-2.5 in-data-whole:[&_svg]:size-3.5"
      onClick={onClick}
    >
      {icon}
      <span className="hidden in-data-whole:@4xl/look:inline">{name}</span>
    </Button>
  )
}
