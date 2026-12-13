/**
 * The new window's sidebar: the main navigation, on the glass at the
 * Window's left (#2742). It holds its place, as wide as the sidebar is
 * kept; its sections come with the next slice. A window too `narrow` for
 * it and the card, as a phone's, draws the card alone until then.
 */
export function Side({ narrow }: { narrow: boolean }) {
  if (narrow) return null
  return <aside data-next-side="" className="w-(--sidebar-width) shrink-0" />
}
