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
  const height = view.bottom - view.top
  if (
    height <= 0 ||
    card.bottom <= card.top ||
    card.bottom > view.bottom + SLIP
  )
    return false
  if (card.top >= view.top - SLIP) return true
  return (
    card.bottom - card.top > height && card.bottom - view.top >= height * MOST
  )
}

/** The Question of `open` the keys answer: the one that holds the focus,
 * while it is in sight, and no other then; with the focus in none, the
 * first in sight. */
export function keyedOf<Ask extends { id: string }>(
  open: readonly Ask[],
  sight: Pick<ReadonlySet<string>, "has">,
  focused: string | undefined
): Ask | undefined {
  const held = open.find(({ id }) => id === focused)
  if (held) return sight.has(held.id) ? held : undefined
  return open.find(({ id }) => sight.has(id))
}

/** Another Task's Question that waits where an entry of this Thread
 * points at it (#4099), as its card says. */
export type Pointing = {
  /** Its Question, by its Project and item: one pointed at twice counts
   * once. */
  question: string
  /** The title of the Task that asks. */
  who: string
  words: string
  at: number
}

/** The key of Question `item` of Project `project`, as `Pointing` names
 * it. */
export const questionOf = (project: string, item: string) =>
  `${project}/${item}`

/** One of those, by the id of the entry that points at it. */
export type Pointed = Pointing & { id: string }

/** Those of `pointing`, by their entries, that wait, in the order of
 * their entries in `items`. */
export function pointedIn(
  items: readonly { id: string }[],
  pointing: ReadonlyMap<string, Pointing>
): Pointed[] {
  if (pointing.size === 0) return []
  return items.flatMap(({ id }) => {
    const one = pointing.get(id)
    return one ? [{ ...one, id }] : []
  })
}

/** What the keys answer in a chat: one of the Thread's own Questions
 * `open`, or an entry of `pointed` whose card stands for another Task's,
 * by {@link keyedOf} over all of them, the Thread's own first. A card
 * not in sight, or not the one keyed, takes no key: a stray Enter answers
 * no Question its Person does not see. */
export function keyedIn(
  open: readonly { id: string }[],
  pointed: readonly { id: string }[],
  sight: Pick<ReadonlySet<string>, "has">,
  focused: string | undefined
): string | undefined {
  return keyedOf([...open, ...pointed], sight, focused)?.id
}

/** Of `pointed`, each Question once, at its first entry: what the line
 * counts. The keys answer any of their cards. */
export function onceEach(pointed: readonly Pointed[]): Pointed[] {
  const seen = new Set<string>()
  return pointed.filter(({ question }) => {
    if (seen.has(question)) return false
    seen.add(question)
    return true
  })
}
