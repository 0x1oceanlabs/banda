/**
 * The cup on the Bar, the widget `machines.awake` (#3074; ADR 0097, "By
 * hand"): this machine kept awake by the Person's hand, and why it is
 * awake now. Steam rises from it while a hand keeps it. A click opens its
 * card: Keep it awake, for an hour, until 18:00 or until turned off, and
 * the two rules that keep it so by themselves, each a key of its
 * `machine.toml` written as Settings → Machines writes it, so the two
 * are one thing.
 *
 *   in    machine.toml   `awake-until`, `awake-while-working` and
 *                        `awake-plugged-in`, as the look reads them
 *         machine.power  why its engine holds it awake now
 *         lists          how many of its Agents' Turns run (`useTurnsOn`)
 *         machines.get   its system and battery, while the card is open
 *   draws the cup, steaming while kept by hand, why in its title; its
 *         card: the switch and how long, the two rules, why now, what
 *         still sleeps it, and on Windows that it is not there yet
 *   runs  `keys.settings_set` and `keys.settings_reset` of machine.toml
 *         on this machine's engine, as the Person
 *
 * It holds this machine alone: the window's own. Another machine's card
 * says why that one is awake.
 */
import type { AwakeWhy } from "@banda/contract/machines"
import { cleanPower, hearPower } from "@banda/core"
import { useHereNamed } from "@banda/core/react"
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { Switch } from "@banda/ui/components/switch"
import { useMinute } from "@banda/ui/hooks/use-now"
import { useRead } from "@banda/ui/hooks/use-read"
import { cn } from "@banda/ui/lib/utils"
import type { Widget, WidgetProps } from "@banda/ui/module"
import { CoffeeIcon } from "lucide-react"
import { useEffect, useMemo, useState } from "react"
import { useTurnsOn } from "../../calls/battery"
import { HERE } from "../../calls/stores"
import { useLookSettings } from "../../look"
import {
  AWAKE_UNTIL,
  awakeNowWords,
  type ByHand,
  byHandChoices,
  byHandPicked,
  byHandValue,
} from "../../machines/by-hand"
import { useByHand } from "../../settings/KeepAwakeRow"
import {
  FILE,
  useAsk,
  useAwakeSwitches,
  useRefused,
  writeMachine,
} from "../../settings/machine-settings"
import { type AwakeKey, lidLine } from "../../settings/machines"
import { AWAKE } from "../widget-ids"

/** The two rules, as the card names them under "Also by itself". */
const RULES: readonly { key: AwakeKey; title: string }[] = [
  { key: "awake-while-working", title: "While Agents work" },
  { key: "awake-plugged-in", title: "While plugged in" },
]

/** Why this machine's engine holds it awake, as it says on
 * `machine.power`; none before it says, or from an engine older than it. */
function useAwakeWhy(engine: WidgetProps["engine"]) {
  const [why, setWhy] = useState<AwakeWhy | null>()
  useEffect(
    () =>
      hearPower(
        engine,
        (said) => setWhy(cleanPower(said).awake),
        () => setWhy(undefined)
      ),
    [engine]
  )
  return why
}

/** The cup, as the top of this file says. */
function AwakeWidget({ engine }: WidgetProps) {
  const name = useHereNamed()?.name ?? "this machine"
  const now = useMinute()
  const keyed = useLookSettings()[FILE]
  const { by, picked } = useByHand(keyed?.[AWAKE_UNTIL], now)
  const why = useAwakeWhy(engine)
  const turns = useTurnsOn(HERE)
  const [open, setOpen] = useState(false)
  // Its engine holds nothing for the hand, as on Windows: no steam.
  const held = by !== "off" && why !== null
  const words = awakeNowWords(by, why, turns, now)
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <button
            type="button"
            aria-label={`Keep ${name} awake`}
            title={words}
            data-held={held || undefined}
            className={cn(
              "flex h-6 items-center rounded-control px-2 text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-popup-open:bg-muted data-popup-open:text-foreground",
              held && "text-foreground"
            )}
          />
        }
      >
        <Cup steam={held} />
      </PopoverTrigger>
      <PopoverContent
        align="end"
        sideOffset={6}
        aria-label={`Keep ${name} awake`}
        className="w-72 gap-0 p-1.5"
      >
        {open && (
          <Card
            engine={engine}
            name={name}
            by={by}
            words={words}
            onPicked={picked}
          />
        )}
      </PopoverContent>
    </Popover>
  )
}

/** The card, read while it is open. */
function Card({
  engine,
  name,
  by,
  words,
  onPicked,
}: {
  engine: WidgetProps["engine"]
  name: string
  by: ByHand
  words: string
  /** What the Person picked, once written. */
  onPicked: (by: ByHand) => void
}) {
  const now = useMinute()
  const keyed = useLookSettings()[FILE]
  const read = useMemo(() => () => engine.call("machines.get", {}), [engine])
  const naming = useRead(read)
  const got = naming.state === "ready" ? naming.value : undefined
  // Why the Person may not change machine.toml here, as a member at this
  // machine's door: nothing here changes then.
  const refused = useRefused(engine, FILE, true, undefined)
  const { busy, problem, ask } = useAsk()
  const rules = useAwakeSwitches(engine, keyed, got, ask)
  // Nothing holds a machine on Windows yet (ADR 0090).
  const windows = /^Windows\b/.test(got?.system ?? "")
  const can = !refused && !windows
  const held = by !== "off"
  const pick = (to: ByHand | undefined) => {
    if (to === undefined || busy) return
    void ask(async () => {
      await writeMachine(engine, AWAKE_UNTIL, byHandValue(to))
      onPicked(to)
    })
  }
  const foot = windows
    ? "Not on Windows yet: Banda keeps nothing awake there."
    : [words, "Its screen still sleeps.", lidLine(got?.battery, got?.system)]
        .filter(Boolean)
        .join(" ")
  return (
    <div className="flex flex-col">
      <div className="flex min-h-8 items-center gap-2 px-2">
        <PopoverTitle className="flex-1 text-ui font-semibold">
          Keep {name} awake
        </PopoverTitle>
        {can ? (
          <Switch
            label={`Keep ${name} awake`}
            on={held}
            onChange={(on) => pick(on ? "turned-off" : "off")}
          />
        ) : (
          <Switch label={`Keep ${name} awake`} on={held} disabled />
        )}
      </div>
      <div
        role="group"
        aria-label="How long"
        className="flex flex-wrap gap-1 px-2 pt-1 pb-2"
      >
        {byHandChoices(by, now)
          .filter((one) => one.id !== "off")
          .map((one) => (
            <button
              key={one.id}
              type="button"
              aria-pressed={held && one.by === by}
              disabled={!can}
              onClick={() => pick(byHandPicked(one.id, by))}
              className="h-6 rounded-full border px-2.5 text-meta text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50 aria-pressed:border-transparent aria-pressed:bg-secondary aria-pressed:text-foreground"
            >
              {one.words}
            </button>
          ))}
      </div>
      <div className="mx-1 border-t" />
      <div className="px-2 pt-2 pb-1 text-meta text-muted-foreground">
        Also by itself
      </div>
      {RULES.map(({ key, title }) => (
        <div key={key} className="flex min-h-8 items-center gap-2 px-2">
          <span className="flex-1 text-ui">{title}</span>
          {refused ? (
            <Switch label={title} on={rules.on(key)} disabled />
          ) : (
            <Switch
              label={title}
              on={rules.on(key)}
              onChange={(on) => !busy && rules.turn(key, on)}
            />
          )}
        </div>
      ))}
      <div className="mx-1 mt-1 border-t" />
      <p className="px-2 pt-2 pb-1 text-meta text-muted-foreground">
        {[foot, refused].filter(Boolean).join(" ")}
      </p>
      {problem && (
        <p role="alert" className="px-2 pb-1 text-meta text-destructive">
          {problem}
        </p>
      )}
    </div>
  )
}

/** The cup, with lucide's lines: its steam shows while a hand keeps the
 * machine awake. Still, so the window draws nothing for it while it
 * steams (ADR 0117). */
function Cup({ steam }: { steam: boolean }) {
  return (
    <svg
      aria-hidden
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      className="size-3.5"
    >
      <g className={cn("transition-opacity", !steam && "opacity-0")}>
        <path d="M6 2v2" />
        <path d="M10 2v2" />
        <path d="M14 2v2" />
      </g>
      <path d="M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1" />
    </svg>
  )
}

export const awakeWidget: Widget = {
  id: AWAKE,
  name: "Keep awake",
  icon: CoffeeIcon,
  about:
    "Keeps this machine awake by your hand, for an hour, until 18:00 or until you turn it off, and says why it is awake now; steam rises while you keep it.",
  Widget: AwakeWidget,
}
