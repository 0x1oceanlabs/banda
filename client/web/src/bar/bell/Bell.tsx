/**
 * The bell: Quiet and the last notices in one card on the Bar (#4436;
 * Roma, 2026-12-19: "всё в одном месте, а не разбросано в двух местах").
 * ADR 0048, decision 3, and ADR 0098, decision 21, as amended that day.
 *
 *   in    Quiet, the Person's (`calls/quiet.ts`); what fills the Slot
 *         `bar.bell`, the notifications App's last notices
 *   draws the bell, crossed while Quiet is on, the one crossfading into
 *         the other; its card: Quiet's switch, its key and its words, for
 *         30 minutes, an hour or until 9:00, where it holds beyond this
 *         machine; then the last notices
 *   runs  `network.quiet` through Quiet's store, its one writer
 *
 * Its id is the one `[bar]` named the notifications' bell by, so no bar
 * changes. Taken off the bar, Quiet stays on its key and in the Banda
 * menu. A phone has no Bar: there it stands in the list's foot (#3968).
 */
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { Switch } from "@banda/ui/components/switch"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { MENU_KEY, MENU_SEPARATOR } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import type { Widget, WidgetProps } from "@banda/ui/module"
import { useSlot } from "@banda/ui/slots"
import { BellIcon, BellOffIcon } from "lucide-react"
import { type RefObject, useRef, useState } from "react"
import {
  carriedLine,
  choicesAt,
  quiet,
  quietWords,
  useQuiet,
  useQuietCarried,
  useQuietHereOnly,
} from "../../calls/quiet"
import { PushAsk } from "../../devices/PushAsk"
import { usePhone } from "../../phone"
import { BELL } from "../widget-ids"

/** The bell and the crossed bell crossfade (spec §2.1). */
const FADES = "transition-opacity duration-(--dur-fast) ease-(--ease)"

export function Bell({ engine }: Pick<WidgetProps, "engine">) {
  const on = useQuiet()
  const phone = usePhone()
  const keyFor = useKeyLabel()
  const [open, setOpen] = useState(false)
  const quietAt = useRef<HTMLElement>(null)
  // When the card last opened: what its choices and words are of.
  const [now, setNow] = useState(Date.now)
  const quieted = on !== "off"
  const words = quietWords(on, now)
  const named = !quieted ? "Notifications" : on === "on" ? "Quiet on" : words
  const key = keyFor("quiet.toggle")
  return (
    <Popover
      open={open}
      onOpenChange={(opens) => {
        if (opens) setNow(Date.now())
        setOpen(opens)
      }}
    >
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={named}
            // Its tip says Quiet's key in force, as the foot's did, and
            // that the key is Quiet's.
            title={
              key ? `${named}${quieted ? "" : " · Quiet"} (${key})` : named
            }
            data-quiet={quieted ? "" : undefined}
            className="relative text-muted-foreground hover:text-foreground data-popup-open:text-foreground"
          />
        }
      >
        <BellIcon className={cn(FADES, quieted && "opacity-0")} />
        <BellOffIcon
          className={cn("absolute", FADES, !quieted && "opacity-0")}
        />
      </PopoverTrigger>
      <PopoverContent
        aria-label="Notifications"
        variant="menu"
        // Quiet's switch first, so no key put pushes aside by chance.
        initialFocus={() =>
          quietAt.current?.querySelector<HTMLElement>("[role=switch]") ?? true
        }
      >
        {/* A wide tab's offer of pushes, while they are off here; a
            phone's stands over its list (#4596). */}
        {!phone && <PushAsk engine={engine} at="bell" />}
        <Quiet
          at={quietAt}
          words={words}
          quieted={quieted}
          keyed={key}
          now={now}
        />
        <Notices close={() => setOpen(false)} />
      </PopoverContent>
    </Popover>
  )
}

/** Quiet's part of the card: on or off, for how long, and where it holds. */
function Quiet({
  at,
  words,
  quieted,
  keyed,
  now,
}: {
  at: RefObject<HTMLElement | null>
  words: string
  quieted: boolean
  keyed: string | undefined
  now: number
}) {
  const hereOnly = useQuietHereOnly()
  const carried = carriedLine(useQuietCarried())
  return (
    <section
      ref={at}
      aria-label="Quiet"
      className="flex flex-col gap-1 px-2 pt-1.5 pb-2"
    >
      <div className="flex items-center gap-2">
        <span className="mr-auto text-ui font-medium">{words}</span>
        {keyed && <span className={MENU_KEY}>{keyed}</span>}
        <Switch
          label="Quiet"
          on={quieted}
          onChange={(turned) => quiet.turn(turned ? "on" : "off")}
        />
      </div>
      <p className="text-meta text-muted-foreground">
        No sounds, no notifications, marks do not call. The inbox still fills.
      </p>
      {quieted && hereOnly && (
        <p className="text-meta text-muted-foreground">
          Not on your other machines: the network&apos;s log is full.
        </p>
      )}
      {quieted && carried.length > 0 && (
        <p className="text-meta text-muted-foreground">
          {carried.map((part, at) =>
            typeof part === "string" ? (
              part
            ) : (
              <span key={at} className="font-medium text-foreground">
                {part.name}
              </span>
            )
          )}
        </p>
      )}
      <div className="flex flex-wrap gap-1 pt-1">
        {choicesAt(now).map(({ words, quiet: until }, at) =>
          until === "on" ? null : (
            <Button
              key={words}
              variant="outline"
              size="xs"
              // From the moment it is picked.
              onClick={() => quiet.turn(choicesAt(Date.now())[at]!.quiet)}
            >
              {words}
            </Button>
          )
        )}
      </div>
    </section>
  )
}

/** What the Apps put under Quiet: the last notices. */
function Notices({ close }: { close: () => void }) {
  const fills = useSlot("bar.bell")
  if (fills.length === 0) return null
  return (
    <>
      <div role="separator" className={MENU_SEPARATOR} />
      {fills.map(({ id, Fill }) => (
        <Fill key={id} close={close} />
      ))}
    </>
  )
}

export const bellWidget: Widget = {
  id: BELL,
  name: "Notifications",
  icon: BellIcon,
  about: "Quiet, and the last notices again.",
  Widget: Bell,
}
