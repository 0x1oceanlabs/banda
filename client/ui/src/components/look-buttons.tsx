import { Maximize2Icon, PanelRightIcon } from "lucide-react"
import { Button } from "./button"

/** The opener of what Quick Look shows now, when a block of a Pane opened
 * it: the step's start (#3654). None once Quick Look closes, or shows
 * what another road opened. */
let looked: HTMLElement | null = null
/** Whether a block opened Quick Look since it last showed something. */
let fresh = false

/** Quick Look was opened from `opener`, a block's `data-quick-look` button:
 * ← and → step from it to the blocks beside it. */
export function lookedFrom(opener: HTMLElement | null): void {
  looked = opener
  fresh = true
}

/** Quick Look shows something new: what no block opened, as a file of
 * Files or a Pane an Agent opened, has no blocks to step through. */
export function settleLook(): void {
  if (!fresh) looked = null
  fresh = false
}

/** Quick Look closed: no block steps on from what it showed. */
export function forgetLook(): void {
  looked = null
  fresh = false
}

/** Whether `element` is the Quick Look button of the block Quick Look
 * shows. */
export function isLooked(element: Element | null): boolean {
  return looked !== null && element === looked
}

/**
 * Steps Quick Look to the block `by` before or after the one it shows, in
 * the order its Pane draws them: images, tables, diagrams and Visuals,
 * each opened as its own Quick Look button opens it, so each keeps its
 * own road (#3654). Whether a block opened what Quick Look shows: then
 * the key was a step, even at the first or the last.
 */
export function stepLook(by: 1 | -1): boolean {
  const from = looked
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

/** Where the block Quick Look shows stands among its Pane's, from 1, as
 * "2 / 3" says it; none when no block opened what it shows. */
export function lookPlace(): { at: number; of: number } | null {
  const from = looked
  if (!from?.isConnected) return null
  const blocks = blocksBeside(from).filter(shown)
  const at = blocks.indexOf(from)
  return at < 0 ? null : { at: at + 1, of: blocks.length }
}

/** The blocks of the tile `from` is in, in the order it draws them. */
const blocksBeside = (from: HTMLElement) => [
  ...(
    from.closest("[data-tile], [data-peek]") ?? from.ownerDocument.body
  ).querySelectorAll<HTMLElement>("[data-quick-look]"),
]

const shown = (block: HTMLElement) => block.checkVisibility?.() ?? true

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
