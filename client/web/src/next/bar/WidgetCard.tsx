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
 *         and there is one thing, with the file's one writer; what stays
 *         on the Bar has no way off it (`staysOn`)
 *   gives `onGo` with the part it goes to; `onClose` on Esc, its ×, or a
 *         press elsewhere
 */
import { rowsOf } from "@banda/contract/settings"
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverClose,
  PopoverContent,
  PopoverTitle,
} from "@banda/ui/components/popover"
import { XIcon } from "lucide-react"
import type { RefObject } from "react"
import { PARTS, type Part, staysOn } from "../../bar/layout/placed"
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

export function WidgetCard({
  of: { id, name, when, settings },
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
  /** What has the keys once it closed. */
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
        sideOffset={6}
        finalFocus={back}
        className="w-105 max-w-[calc(100vw-1rem)] gap-0 p-0"
      >
        <div className="flex items-center gap-1.5 border-b px-4 py-2">
          <PopoverTitle>{name}</PopoverTitle>
          <span className="flex-1 text-meta text-muted-foreground">widget</span>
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
        </div>
        {settings ? (
          <div className="py-1">
            <Fields {...settings} />
          </div>
        ) : (
          <p className="px-4 py-3 text-meta text-muted-foreground">
            Nothing to set{when && `: it ${when}`}.
          </p>
        )}
        <div className="flex flex-wrap items-center gap-1 border-t p-2 text-muted-foreground">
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
          {zone !== "off" && !staysOn(id) && (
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
