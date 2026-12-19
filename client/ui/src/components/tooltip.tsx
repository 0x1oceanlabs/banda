/**
 * Banda's one tooltip, the kit's `.b-tip` (#4428; Roma, 2026-12-19: "везде
 * одна, и у кнопок"): the text's colour as its ground, the meta size, the
 * small radius, over everything. A `Button` with a `title` shows it so,
 * and cut text (`CutTips`), the sidebar's edge and a widget's name on the
 * Bar take its look; nothing draws a tip of its own
 * (`client/web/src/tooltips.test.ts`). shadcn's Tooltip, on Base UI.
 */
import { Tooltip as TooltipPrimitive } from "@base-ui/react/tooltip"
import type { ReactElement, ReactNode } from "react"
import { cn } from "../lib/utils"

/** How long the pointer rests before a tip shows (ADR 0098, spec §2.5). */
export const TIP_REST = 500

/** A tip's look, which every tip takes. */
export const TIP =
  "w-max max-w-80 rounded-small bg-foreground px-2 py-1 text-meta break-words text-background"

/** The page's tips, as one: once one shows, the next along a row of
 * buttons shows at once. Drawn once, at the page's root. */
function TooltipProvider({ children }: { children: ReactNode }) {
  return (
    <TooltipPrimitive.Provider delay={TIP_REST}>
      {children}
    </TooltipPrimitive.Provider>
  )
}

/** A title split from the key `keyFor` writes after it, "Search (Alt+K)":
 * the key is quieter. */
const KEYED = /^(.+) \(((?:Alt|Ctrl|Shift|Cmd|Super|Meta|Win|⌘|⌥|⇧|⌃)[^()]*)\)$/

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

/** `trigger` with `says` as its tip, below it, fading as the Top layer
 * does. It never takes the pointer. */
function Tip({ says, trigger }: { says: string; trigger: ReactElement }) {
  return (
    <TooltipPrimitive.Root disableHoverablePopup>
      <TooltipPrimitive.Trigger render={trigger} />
      <TooltipPrimitive.Portal>
        <TooltipPrimitive.Positioner
          side="bottom"
          sideOffset={6}
          className="isolate z-top"
        >
          <TooltipPrimitive.Popup
            data-slot="tip"
            className={cn(
              TIP,
              "transition-opacity duration-(--dur-fast) ease-(--ease) data-ending-style:opacity-0 data-ending-style:duration-(--dur-out) data-ending-style:ease-(--ease-exit) data-instant:transition-none data-starting-style:opacity-0"
            )}
          >
            <Words says={says} />
          </TooltipPrimitive.Popup>
        </TooltipPrimitive.Positioner>
      </TooltipPrimitive.Portal>
    </TooltipPrimitive.Root>
  )
}

export { Tip, TooltipProvider }
