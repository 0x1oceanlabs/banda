import {
  type ComponentPropsWithRef,
  createContext,
  useContext,
  type ReactNode,
} from "react"
import { AGENTS_FILE } from "@banda/contract/agents"
import { useFile } from "@banda/ui/lib/look"
import { MENU_BUTTON, MENU_KEY } from "@banda/ui/lib/menu-row"

/** A control in the composer's footer (ADR 0058, decision 8): 28px with a
 * button's corner (24 with the small one in the line under the box,
 * {@link UNDER}), its words meta-sized, muted until hovered or open;
 * its hover the raised fill, which shows on the composer's block. For a
 * ghost `Button` of size `sm`. */
export const FOOTER_CONTROL =
  "h-7 gap-1.5 rounded-control px-2 text-meta font-normal text-muted-foreground hover:bg-raised hover:text-foreground aria-expanded:bg-raised aria-expanded:text-foreground dark:hover:bg-raised in-data-[slot=composer-under]:h-6 in-data-[slot=composer-under]:rounded-small"

/** What the one control of the composer's footer whose words give way
 * takes, where its column is narrow (#4538): it shrinks to a control's
 * width, clipping what it holds, while the icons beside it stay whole. */
export const FOOTER_GIVES = "min-w-7 shrink overflow-hidden"

/** Whether what a Task runs with stands in the line under the message
 * box, as `agents.toml`'s `message-box` says (#5707), or in the box. */
export const useUnderBox = () => useFile(AGENTS_FILE).message_box === "under"

/** The line under the box (#5707): 4 px under it and 24 high, and 6 px
 * over the dock's edge, of the dock's 16. A control in it is 24 with the
 * small corner ({@link FOOTER_CONTROL}); access stands after the model
 * (`ModeMenu`). The box and its lines share two columns (#5716): a
 * sign's middle at 22 px from the box's edge and the words at 46. So the
 * Agent's sign, 16 px, stands under the box's + in its own control
 * (`WhoPicker`), or in the model's where a draft's model carries it
 * (`HowPicker`), and the model's name under the box's words. Each
 * control says its own part, by the line's `data-slot`. */
export const UNDER =
  "-mt-0.5 -mb-2.5 flex h-6 min-w-0 items-center gap-0.5 px-2"

/** How far the box's bottom stands over where it would, while that line
 * is there: {@link UNDER}'s 4 and 24, less the 10 it takes of the
 * dock's own room. */
export const UNDER_TAKES = 18

/** {@link FOOTER_CONTROL} with only an icon, for a ghost `Button` of size
 * `icon-sm`. */
export const FOOTER_ICON =
  "rounded-control text-muted-foreground hover:bg-raised hover:text-foreground aria-expanded:bg-raised aria-expanded:text-foreground dark:hover:bg-raised [&_svg:not([class*='size-'])]:size-3.5 in-data-[slot=composer-under]:h-6 in-data-[slot=composer-under]:rounded-small"

/** What gives way as the message box narrows, in this order, by the box's
 * own width (`@container/box`, #5762), so the fullest row still fits: the
 * sign of an account near its limit, whose share stays, as it calls; the
 * context's share, whose ring stays; then all fold into the one ⋯
 * ({@link Folded}), as {@link FOLD_PROBE} goes. A control more in the row
 * moves all of them. */
export const WARNED_SIGN = "hidden @min-[22rem]/box:block"
export const CONTEXT_SHARE = "hidden @min-[19rem]/box:inline"
export const FOLD_PROBE = "@min-[17.5rem]/box:hidden"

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

/** Whether a control is drawn in the line under the box ({@link UNDER}),
 * which the composer says around that line: the same control stands
 * elsewhere too, as in Settings, whatever the look. */
export const InUnder = createContext(false)

/** Where a control's own menu stands along its trigger: from the
 * trigger's left edge in the line under the box, where from its right
 * it ran over the sidebar; else from its right, as it was. */
export const useFoldAlign = (fold: (() => void) | null) =>
  useContext(InUnder) && !fold ? ("start" as const) : ("end" as const)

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
