/**
 * What the new window shows beside its card, by the room it has (#2742,
 * rows 95 and 97; ADR 0188): its list at the left where the sidebar is
 * shown, none while a Pane is over the whole window, and narrow one at a
 * time: the list across the card where it is asked for or nothing has
 * the focus, else the card. The old window's sidebar is not this one's.
 */
export type Sides = {
  /** Narrow: the list or the card, one at a time. */
  single: boolean
  /** The list is drawn. */
  shown: boolean
  /** It is drawn across the card, which takes no key under it. */
  across: boolean
  /** It is hidden, and slides out over the card under the pointer
   * (`slide.ts`). */
  slides: boolean
}

export function sidesOf(
  next: boolean,
  narrow: boolean,
  over: boolean,
  sidebar: boolean,
  zoomed: boolean,
  focused: boolean
): Sides {
  const single = next && narrow
  const shown = next && !zoomed && (single ? over || !focused : sidebar)
  const slides = next && !zoomed && !single && !sidebar
  return { single, shown, across: single && shown, slides }
}
