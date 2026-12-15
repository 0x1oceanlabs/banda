import { Maximize2Icon, PanelRightIcon } from "lucide-react"
import { Button } from "./button"

/** The opener of what Quick Look shows now, when a block of a Pane opened
 * it: the step's start (#3654). None once Quick Look closes. */
let looked: HTMLElement | null = null

/** Quick Look was opened from `opener`, a block's `data-quick-look` button:
 * ← and → step from it to the blocks beside it. */
export function lookedFrom(opener: HTMLElement | null): void {
  looked = opener
}

/** Quick Look closed: no block steps on from what it showed. */
export function forgetLook(): void {
  looked = null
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
  const pane = from.closest("section") ?? from.ownerDocument.body
  const blocks = [
    ...pane.querySelectorAll<HTMLElement>("[data-quick-look]"),
  ].filter((block) => block.checkVisibility?.() ?? true)
  const next = blocks[blocks.indexOf(from) + by]
  if (next) {
    // The keys go on from it: Space on it closes, Tab from it goes on.
    next.focus({ preventScroll: true })
    next.scrollIntoView({ block: "nearest" })
    next.click()
  }
  return true
}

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
