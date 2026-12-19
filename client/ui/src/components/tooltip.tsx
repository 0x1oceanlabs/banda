/**
 * Banda's one tooltip, the kit's `.b-tip` (#4428; Roma, 2026-12-19: "везде
 * одна, и у кнопок"): the text's colour as its ground, the meta size, the
 * small radius, over everything. One for the whole page, as the system's
 * title was: the pointer resting on what carries `data-tip` shows its
 * words below it, and the next along a row at once. A `Button` with a
 * `title` carries it; cut text (`CutTips`), the sidebar's edge, the width
 * marks and a widget's name on the Bar take its look. Nothing draws a tip
 * of its own (`client/web/src/tooltips.test.ts`). shadcn's Tooltip, on
 * Base UI, with no trigger: a button keeps its own state and its focus.
 */
import { Tooltip as TooltipPrimitive } from "@base-ui/react/tooltip"
import { useEffect, useState } from "react"
import { cn } from "../lib/utils"

/** How long the pointer rests before a tip shows (ADR 0098, spec §2.5). */
export const TIP_REST = 500

/** How long after a tip goes the next shows at once, along a row. */
const WARM = 400

/** A tip's look, which every tip takes. */
export const TIP =
  "w-max max-w-80 rounded-small bg-foreground px-2 py-1 text-meta break-words text-background"

/** What carries a tip, and its words. */
export const TIP_ATTRIBUTE = "data-tip"

/** A key as `keyFor` writes it after a title, "Search (Alt+K)", "Later
 * (Z)": quieter in the tip. */
const KEYED =
  /^(.+) \(((?:(?:Alt|Ctrl|Shift|Cmd|Super|Meta|Win)\+)*(?:[A-Z0-9]|F\d{1,2}|Esc|Enter|Tab|Space|Delete|Backspace|Home|End|PageUp|PageDown|[←→↑↓,./;'[\]\\`=+-])|[⌘⌥⇧⌃]+\S+)\)$/

function Words({ says }: { says: string }) {
  const keyed = KEYED.exec(says)
  if (!keyed) return says
  return (
    <>
      {keyed[1]}
      <span className="ml-1.5 opacity-60">{keyed[2]}</span>
    </>
  )
}

/** What the pointer is on that carries a tip, if anything. */
const tipped = (target: EventTarget | null) =>
  target instanceof Element
    ? (target.closest(`[${TIP_ATTRIBUTE}]`) ?? undefined)
    : undefined

/** The page's one tip, drawn once at its root. */
function Tips() {
  // What it is on and says, kept while it fades.
  const [tip, setTip] = useState<{ on: Element; says: string; open: boolean }>()
  useEffect(() => {
    let rest: ReturnType<typeof setTimeout> | undefined
    let went = -Infinity
    const hide = () => {
      clearTimeout(rest)
      setTip((was) => {
        if (!was?.open) return was
        went = performance.now()
        return { ...was, open: false }
      })
    }
    const over = (event: PointerEvent) => {
      const on = tipped(event.target)
      if (!on) return hide()
      clearTimeout(rest)
      const show = () =>
        setTip({ on, says: on.getAttribute(TIP_ATTRIBUTE) ?? "", open: true })
      if (performance.now() - went < WARM) show()
      else rest = setTimeout(show, TIP_REST)
    }
    const out = (event: PointerEvent) => {
      if (tipped(event.relatedTarget) !== tipped(event.target)) hide()
    }
    document.addEventListener("pointerover", over)
    document.addEventListener("pointerout", out)
    // A press, a key or a scroll takes it away, as the system's did.
    for (const leave of ["pointerdown", "keydown", "wheel"] as const)
      document.addEventListener(leave, hide, true)
    return () => {
      clearTimeout(rest)
      document.removeEventListener("pointerover", over)
      document.removeEventListener("pointerout", out)
      for (const leave of ["pointerdown", "keydown", "wheel"] as const)
        document.removeEventListener(leave, hide, true)
    }
  }, [])
  return (
    <TooltipPrimitive.Root
      open={!!tip?.open && tip.on.isConnected}
      onOpenChange={(open) => !open && setTip((was) => was && { ...was, open })}
      disableHoverablePopup
    >
      <TooltipPrimitive.Portal>
        <TooltipPrimitive.Positioner
          anchor={tip?.on}
          side="bottom"
          sideOffset={6}
          className="isolate z-top"
        >
          <TooltipPrimitive.Popup
            data-slot="tip"
            className={cn(
              TIP,
              "transition-opacity duration-(--dur-fast) ease-(--ease) data-ending-style:opacity-0 data-ending-style:duration-(--dur-out) data-ending-style:ease-(--ease-exit) data-starting-style:opacity-0"
            )}
          >
            <Words says={tip?.says ?? ""} />
          </TooltipPrimitive.Popup>
        </TooltipPrimitive.Positioner>
      </TooltipPrimitive.Portal>
    </TooltipPrimitive.Root>
  )
}

export { Tips }
