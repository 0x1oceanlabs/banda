/**
 * A menu's row, written once (the Banda look, "The Top layer: menus"): a
 * dropdown's, a context menu's and a select's parts draw with these, so
 * every menu of the Window reads the same. A row's own lucide icon is
 * muted by a rule in `:where()`, which has no specificity: a row in
 * focus, a destructive row and a colour the icon names win over it, and
 * a mark or an Emblem is left as it is.
 */
export const MENU_ROW =
  "relative flex min-h-7.5 cursor-default items-center gap-2 rounded-control px-2 py-1 text-ui outline-hidden select-none focus:bg-accent focus:text-accent-foreground not-data-[variant=destructive]:focus:**:text-accent-foreground data-inset:pl-8 data-disabled:pointer-events-none data-disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4 [:where(&>svg.lucide)]:text-muted-foreground"

/** The word over a group of rows. */
export const MENU_LABEL =
  "px-2 pt-1.5 pb-0.5 text-small font-medium text-muted-foreground data-inset:pl-8"

/** The line between two groups, short of the menu's edges. */
export const MENU_SEPARATOR = "pointer-events-none mx-1.5 my-1 h-px bg-border"

/** A row's key, at its right, as plain words: "Alt+W". */
export const MENU_KEY = "ml-auto text-meta text-muted-foreground"

/** A row that is a button of a popover's own, where the popover is no
 * menu: the row's size and corner, lit under the pointer and in focus,
 * its own icon 16 px and muted. */
export const MENU_BUTTON =
  "flex min-h-7.5 w-full items-center gap-2 rounded-control px-2 py-1 text-left text-ui outline-none focus-visible:bg-accent enabled:hover:bg-accent [&>svg]:shrink-0 [&>svg:not([class*='size-'])]:size-4 [:where(&>svg.lucide)]:text-muted-foreground"
