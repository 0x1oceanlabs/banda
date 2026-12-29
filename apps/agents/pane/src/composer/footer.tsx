import {
  type ComponentPropsWithRef,
  createContext,
  type ReactNode,
} from "react"
import { MENU_BUTTON, MENU_KEY } from "@banda/ui/lib/menu-row"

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

/** What gives way as the message box narrows, in this order, by the box's
 * own width (`@container/box`, #5762), so the fullest row still fits: the
 * sign of an account near its limit, whose share stays, as it calls; the
 * context's share, whose ring stays; then all fold into the one ⋯
 * ({@link Folded}), as {@link FOLD_PROBE} goes. A control more in the row
 * moves all of them. */
export const WARNED_SIGN = "hidden @min-[22rem]/box:block"
export const CONTEXT_SHARE = "hidden @min-[19rem]/box:inline"
export const FOLD_PROBE = "@min-[17.5rem]/box:hidden"

/** In a new one's row (ADR 0231, decision 3) its machine's name goes
 * first, then the effort's word, whole, never cut, then the word of its
 * copy; its Project's name then gives way by itself, and these three keep
 * their signs. */
export const MACHINE_NAME = "hidden min-w-0 truncate @min-[32.5rem]/box:inline"
export const EFFORT_WORD = "hidden @min-[28rem]/box:inline"
export const COPY_WORD = "hidden @min-[27.5rem]/box:inline"

/** Where the message box is narrowest, its foot folds Mode, Account
 * and Model into one ⋯ (#4538, Roma's pick). Inside that ⋯ each control
 * draws its own trigger as a row ({@link FoldRow}), opens its own menu
 * beside it, and calls this once a pick in that menu is made, so the ⋯
 * closes with it. Outside it, null: the control is in the foot. */
export const Folded = createContext<(() => void) | null>(null)

/** Where a control's own menu opens: beside its row in the ⋯, else
 * over the foot. */
export const foldSide = (fold: (() => void) | null) =>
  fold ? ("right" as const) : ("top" as const)

/** A control's trigger as a row of the ⋯, for its `render`: its icon,
 * its name, and what is set now, muted at its right. */
export function FoldRow({
  icon,
  name,
  children,
  ...props
}: ComponentPropsWithRef<"button"> & { icon: ReactNode; name: string }) {
  return (
    <button {...props} className={`relative ${MENU_BUTTON}`}>
      {icon}
      {name}
      <span className={`${MENU_KEY} truncate pl-4`}>{children}</span>
    </button>
  )
}
