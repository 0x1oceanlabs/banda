/**
 * A widget's card in Edit bar (#3926; #2742, rows 33 and 49), under the
 * widget: its own settings, then where it goes, for who does not drag it.
 *
 *   in    of        the widget: its name, the keys of its settings
 *                   (`Widget.settings`), and when it shows
 *         zone      where it stands, which the card does not offer
 *         the look  each key's value and what is wrong at it, as
 *                   Settings reads them
 *   draws each key as Settings draws it (`SettingRow`), so a field here
 *         and there is one thing, with the file's one writer
 *   gives `onGo` with the part it goes to; `onClose` on Esc, its ×, or a
 *         press elsewhere
 */
import { rowsOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverClose,
  PopoverContent,
  PopoverHeader,
  PopoverTitle,
} from "@banda/ui/components/popover"
import { XIcon } from "lucide-react"
import type { RefObject } from "react"
import { PARTS, type Part } from "../../bar/layout/placed"
import type { Drawn } from "../../bar/layout/Widgets"
import { useLookSettings } from "../../look"
import { SettingRow } from "../../settings/SettingRow"
import { useWrong } from "../../settings/wrong"
import type { Zone } from "./zones"

const NAMES: Record<Part, string> = {
  left: "Left",
  center: "Centre",
  right: "Right",
}

/** Between the widget, or the tray, and the card, in px. */
const GAP = 6

/** As near as a popover comes to the window's edge, in px: Base UI's own. */
const EDGE = 5

/** As near as this to the tray's middle, the card stands in it, so their
 * edges are one. */
const NEAR = 24

/** How far from under the widget the card, `width` wide, stands to be
 * clear of the tray: below it (`down`), its edges on the tray's where
 * they nearly are (`along`); nothing where the two stand side by side. */
function clearOf(
  widget: HTMLElement | null,
  tray: HTMLElement | null,
  width: number
): { down: number; along: number } {
  const none = { down: 0, along: 0 }
  if (!widget || !tray) return none
  const at = widget.getBoundingClientRect()
  const over = tray.getBoundingClientRect()
  const middle = (at.left + at.right) / 2
  // The window's edge holds the card in, towards the tray.
  const left = Math.max(
    EDGE,
    Math.min(middle - width / 2, innerWidth - EDGE - width)
  )
  if (left + width <= over.left || left >= over.right) return none
  const off = (over.left + over.right) / 2 - middle
  return {
    down: Math.max(0, over.bottom - at.bottom),
    along: Math.abs(off) <= NEAR ? off : 0,
  }
}

export function WidgetCard({
  of: { name, when, settings },
  zone,
  open,
  onClose,
  onGo,
  under,
  back,
}: {
  of: Drawn
  zone: Zone
  open: boolean
  onClose: () => void
  onGo: (to: Zone) => void
  /** The widget, which the card hangs under. */
  under: RefObject<HTMLElement | null>
  /** Edit bar's tray, which has the keys once it closed: the card never
   * stands over its Done. */
  back: RefObject<HTMLElement | null>
}) {
  return (
    <Popover
      open={open}
      onOpenChange={(_, details) => {
        // A press on its own widget is the widget's click, which closes
        // it, or takes it up.
        const { reason, event } = details
        const at =
          reason === "focus-out"
            ? (event as FocusEvent).relatedTarget
            : reason === "outside-press" && event.target
        if (at instanceof Node && under.current?.contains(at))
          return details.cancel()
        onClose()
      }}
    >
      <PopoverContent
        anchor={under}
        align="center"
        sideOffset={({ positioner }) =>
          GAP + clearOf(under.current, back.current, positioner.width).down
        }
        alignOffset={({ positioner }) =>
          clearOf(under.current, back.current, positioner.width).along
        }
        // In a low window it scrolls, and goes to no other side, where the
        // tray is.
        collisionAvoidance={{ side: "none" }}
        className="max-h-(--available-height) overflow-y-auto"
        finalFocus={back}
        size="wide"
      >
        <PopoverHeader className="flex-row items-center gap-2">
          <PopoverTitle className="flex-1">{name}</PopoverTitle>
          <PopoverClose
            render={
              <Button
                variant="ghost"
                size="icon-xs"
                aria-label="Close"
                className="text-muted-foreground"
              />
            }
          >
            <XIcon />
          </PopoverClose>
        </PopoverHeader>
        {settings ? (
          // Settings' rows, at their own inset from the card's edge.
          <div className="-mx-3">
            <Fields {...settings} />
          </div>
        ) : (
          <p className="text-meta text-muted-foreground">
            Nothing to set{when && `: it ${when}`}.
          </p>
        )}
        <div className="-mx-2 flex flex-wrap items-center gap-1 text-muted-foreground">
          {PARTS.filter((part) => part !== zone).map((part) => (
            <Button
              key={part}
              variant="ghost"
              size="xs"
              onClick={() => onGo(part)}
            >
              Move to {NAMES[part]}
            </Button>
          ))}
          {zone !== "off" && (
            <Button
              variant="ghost"
              size="xs"
              className="ml-auto"
              onClick={() => onGo("off")}
            >
              Take off the bar
            </Button>
          )}
        </div>
      </PopoverContent>
    </Popover>
  )
}

/** The keys a widget shows, in its order, as Settings draws them. */
function Fields({ file, keys }: NonNullable<Drawn["settings"]>) {
  const keyed = useLookSettings()[file]
  const wrong = useWrong().get(file) ?? []
  const rows = rowsOf(file)
  return keys.flatMap((key) =>
    rows
      .filter((row) => row.key === key)
      .map((row) => (
        <SettingRow
          key={key}
          plain
          row={row}
          setting={keyed?.[key]}
          problems={wrong.filter((problem) => problem.key === key)}
        />
      ))
  )
}
