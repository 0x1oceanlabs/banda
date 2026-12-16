/**
 * Which Question in the chat the keys answer (#3805). On the composer it
 * was always in sight; in the chat it may be scrolled away, and no key may
 * answer what its Person does not see. Pure, so plain tests cover it.
 */

/** A box on the screen, from its top to its bottom, in px. */
type Span = { top: number; bottom: number }

/** A Question is read and its answers with it once this much of the view
 * is its, where it is taller than the view. */
const MOST = 0.5
/** What a fraction of a pixel may hide of a card wholly in view. */
const SLIP = 1

/** Whether a card at `card` is in sight in the view at `view`: the whole
 * of it, or, of one too tall for that, its answers at its foot and most
 * of the view above them. */
export function inSight(card: Span, view: Span): boolean {
  if (card.bottom <= card.top || card.bottom > view.bottom + SLIP) return false
  if (card.top >= view.top - SLIP) return true
  return card.bottom - view.top >= (view.bottom - view.top) * MOST
}

/** The Question of `open` the keys answer: of those in sight the one that
 * holds the focus, or else the first; none with none in sight. */
export function keyedOf<Ask extends { id: string }>(
  open: readonly Ask[],
  sight: ReadonlySet<string>,
  focused: string | undefined
): Ask | undefined {
  const seen = open.filter(({ id }) => sight.has(id))
  return seen.find(({ id }) => id === focused) ?? seen[0]
}
