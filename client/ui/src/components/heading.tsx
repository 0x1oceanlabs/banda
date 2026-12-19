/**
 * A list's heading, written once (the kit's `.b-section`; #4358): a
 * section's word over its rows, as "Your turn · 3", "Today" or "Open · 2",
 * 10 px over, 8 at the sides, 4 under, at the meta size and 500, muted.
 * The sidebar's sections and days and Overview's groups draw with it; a
 * menu's label is `MENU_LABEL`, smaller.
 */
export const HEADING =
  "flex items-baseline gap-1 px-2 pt-2.5 pb-1 text-meta font-medium text-muted-foreground"

/** How many a heading holds, after its word: "· 3", at 400; nothing
 * where it counts none. Its space is the gap on screen, and a word apart
 * to a screen reader. */
export function HeadingCount({ count }: { count: number | undefined }) {
  if (count === undefined) return null
  return <span className="font-normal tabular-nums"> · {count}</span>
}
