/**
 * A Pane's own buttons where its header has no room for them (#4524,
 * variant A): they fold together into one ⋯, and its menu has each as a
 * row, by its name and key, ticked where it is on. The buttons stay
 * where the Pane portals them (`InHeader`), out of sight: a row runs its
 * button's click and reads its words, so no Pane writes them twice.
 */
import { CheckIcon, EllipsisIcon } from "lucide-react"
import { Fragment, useCallback, useEffect, useRef, useState } from "react"
import { flushSync } from "react-dom"
import { watchWidth } from "../hooks/use-wider-than"
import { type Fold, foldOf, UNFOLDED } from "../lib/header-fold"
import { Button } from "./button"
import { TIP_ATTRIBUTE } from "./tooltip"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "./dropdown-menu"

/** Whether the Pane's buttons in `own` fold in `header`, as it is sized
 * and as they change. */
export function useHeaderFold(
  header: HTMLElement | null,
  own: HTMLElement | null
): boolean {
  const [fold, setFold] = useState<Fold>(UNFOLDED)
  useEffect(() => {
    if (!header || !own) return
    const measure = () => {
      const widths = {
        width: header.clientWidth,
        holds: header.scrollWidth,
        own: own.scrollWidth,
      }
      // Before the frame that shows the change is painted.
      flushSync(() => setFold((was) => foldOf(was, widths)))
    }
    const unwatchOwn = watchWidth(own, measure)
    let unwatch = watchWidth(header, measure)
    // What changes no size, as a button added while folded or a longer
    // title in a header that holds no more, is heard as it changes, and
    // measured once the frame has laid it out, as a watch begun anew
    // hears: read here, in the task of the key that changed it, it would
    // lay the whole window out before its time (#5785).
    const changes = new MutationObserver(() => {
      unwatch()
      unwatch = watchWidth(header, measure)
    })
    changes.observe(header, {
      childList: true,
      subtree: true,
      characterData: true,
    })
    return () => {
      unwatchOwn()
      unwatch()
      changes.disconnect()
    }
  }, [header, own])
  return fold.folded
}

/** One of the Pane's buttons, as its row says it. */
type Row = {
  button: HTMLButtonElement
  name: string
  key: string | undefined
  /** It is on: pressed, or the one picked of its group. */
  on: boolean
  /** It does nothing now. */
  off: boolean
  /** One of a group the Person picks one of, as Files' views. */
  picks: boolean
  /** Its group: a line goes between two. */
  group: Element
  icon: Element | null
  /** It opens a menu or a popover of its own. */
  opens: boolean
}

/** The key a button's tip says after its name: "Info (Ctrl+I)", or
 * "Edit · E". */
function keyIn(name: string, title: string | null): string | undefined {
  if (!title?.startsWith(name)) return undefined
  const rest = title.slice(name.length)
  if (rest.startsWith(" (") && rest.endsWith(")")) return rest.slice(2, -1)
  return rest.startsWith(" · ") ? rest.slice(3) : undefined
}

/** Where `child`, a part of `own`, is drawn among its others: its CSS
 * `order`, as a Pane puts one first or last. */
const orderIn = (own: HTMLElement, button: HTMLElement) => {
  let part: HTMLElement = button
  while (part.parentElement && part.parentElement !== own)
    part = part.parentElement
  return Number(getComputedStyle(part).order) || 0
}

/** Each button in `own` that is drawn there, in the order it shows: one
 * the Pane hides has no row. A tab or a radio is one of a group that
 * picks one. */
function rowsOf(own: HTMLElement): Row[] {
  const buttons = [...own.querySelectorAll("button")].filter(
    (button) => button.getClientRects().length > 0
  )
  const order = new Map(buttons.map((one) => [one, orderIn(own, one)]))
  return buttons
    .sort((a, b) => order.get(a)! - order.get(b)!)
    .flatMap((button) => {
      // Its tip, which a button keeps as Banda's and not the system's.
      const title =
        button.getAttribute(TIP_ATTRIBUTE) ?? button.getAttribute("title")
      const name =
        button.getAttribute("aria-label") || button.textContent?.trim() || title
      if (!name) return []
      const role = button.getAttribute("role")
      return [
        {
          button,
          name,
          key: keyIn(name, title),
          on: ["aria-pressed", "aria-checked", "aria-selected"].some(
            (state) => button.getAttribute(state) === "true"
          ),
          off:
            button.disabled || button.getAttribute("aria-disabled") === "true",
          picks: role === "radio" || role === "tab",
          group: button.closest("[role=radiogroup], [role=tablist]") ?? own,
          icon: button.querySelector("svg"),
          opens: button.hasAttribute("aria-haspopup"),
        },
      ]
    })
}

/** A copy of a button's icon, drawn in its row. */
function IconOf({ icon }: { icon: Element | null }) {
  const draw = useCallback(
    (into: HTMLSpanElement | null) =>
      into?.replaceChildren(...(icon ? [icon.cloneNode(true)] : [])),
    [icon]
  )
  return (
    <span
      ref={draw}
      aria-hidden
      className="flex size-4 shrink-0 text-muted-foreground [&>svg]:size-4"
    />
  )
}

/** The ⋯ that holds the Pane's buttons in `own` while they fold. */
export function HeaderMore({ own }: { own: HTMLElement }) {
  const [rows, setRows] = useState<readonly Row[]>([])
  // A row's button runs once this menu has closed and given the focus
  // back, so a menu or a popover the button opens is not closed with it.
  const picked = useRef<HTMLButtonElement | undefined>(undefined)
  return (
    <DropdownMenu
      onOpenChange={(open) => {
        if (open) setRows(rowsOf(own))
      }}
      onOpenChangeComplete={(open) => {
        const button = picked.current
        picked.current = undefined
        if (!open) button?.click()
      }}
    >
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label="More of this Pane"
            title="More"
            className="shrink-0"
          />
        }
      >
        <EllipsisIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-52">
        {rows.map((row, at) => (
          <Fragment key={at}>
            {at > 0 && rows[at - 1]!.group !== row.group && (
              <DropdownMenuSeparator />
            )}
            <DropdownMenuItem
              disabled={row.off}
              onClick={() => {
                if (row.opens) picked.current = row.button
                else row.button.click()
              }}
            >
              {row.on ? (
                <CheckIcon className="size-4 text-foreground" />
              ) : row.picks ? (
                <span aria-hidden className="size-4 shrink-0" />
              ) : (
                <IconOf icon={row.icon} />
              )}
              {row.name}
              {row.key && (
                <DropdownMenuShortcut>{row.key}</DropdownMenuShortcut>
              )}
            </DropdownMenuItem>
          </Fragment>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
