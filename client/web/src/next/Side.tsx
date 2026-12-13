/**
 * The new window's sidebar: the main navigation, on the glass at the
 * Window's left (#2742). It holds its place, as wide as the sidebar is
 * kept; its sections come with the next slice. A phone's form, where
 * the sidebar is the whole screen, draws the card alone until then.
 */
export function Side() {
  return (
    <aside
      data-next-side=""
      className="w-(--sidebar-width) shrink-0 in-data-phone:hidden"
    />
  )
}
