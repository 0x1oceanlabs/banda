/**
 * Marks the words a Find found, by the highlight `name` of the page's
 * CSS, and the one found now by `<name>-current` over it, beside what
 * another Find marks; what it gives takes just those off again. A browser
 * with no highlights, as Safari before 17.2, shows no marks (#5544).
 */
export function markFound(
  name: string,
  found: readonly Range[],
  current?: Range
): () => void {
  // eslint-disable-next-line no-restricted-properties -- its one reader
  const marks: HighlightRegistry | undefined = CSS.highlights
  if (!marks) return () => {}
  const all = highlight(marks, name)
  // Named after the other, so it shows over it.
  const now = highlight(marks, `${name}-current`)
  for (const range of found) all.add(range)
  if (current) now.add(current)
  return () => {
    for (const range of found) all.delete(range)
    if (current) now.delete(current)
  }
}

/** The page's highlight `name`: one for every Find's words, as the CSS
 * names it once. */
function highlight(marks: HighlightRegistry, name: string): Highlight {
  const kept = marks.get(name) ?? new Highlight()
  marks.set(name, kept)
  return kept
}
