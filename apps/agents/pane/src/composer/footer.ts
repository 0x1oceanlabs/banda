/** A control in the composer's footer (ADR 0058, decision 8): 28px with a
 * button's corner, its words meta-sized, muted until hovered or open;
 * its hover the raised fill, which shows on the composer's block. For a
 * ghost `Button` of size `sm`. */
export const FOOTER_CONTROL =
  "h-7 gap-1.5 rounded-control px-2 text-meta font-normal text-muted-foreground hover:bg-raised hover:text-foreground aria-expanded:bg-raised aria-expanded:text-foreground dark:hover:bg-raised"

/** What the one control of the composer's footer whose words give way
 * takes, where its column is narrow (#4538): it shrinks to a control's
 * width, clipping what it holds, while the icons beside it stay whole. */
export const FOOTER_GIVES = "min-w-7 shrink overflow-hidden"

/** {@link FOOTER_CONTROL} with only an icon, for a ghost `Button` of size
 * `icon-sm`. */
export const FOOTER_ICON =
  "rounded-control text-muted-foreground hover:bg-raised hover:text-foreground aria-expanded:bg-raised aria-expanded:text-foreground dark:hover:bg-raised [&_svg:not([class*='size-'])]:size-3.5"
