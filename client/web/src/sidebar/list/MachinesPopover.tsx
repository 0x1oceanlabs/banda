/**
 * The machines in the sidebar's foot (ADR 0098, decisions 18 and 21, as
 * Roma drew them again on 2026-12-05 and 2026-12-06; #2036, stage 6): one
 * dot for them all, with no icon. It is green unless a machine needs the
 * Person: one that asks to sign in, or refuses, takes a call's colour and
 * says so beside the dot, "mac asks". A machine asleep or away is no
 * matter, as a Mac shut for the night: its tooltip and the list say it,
 * the dot does not. A screen reader hears them all. A click lists them,
 * each with how it stands, its battery and whether it stays awake (ADR
 * 0097), Start where Banda is
 * stopped there, and Machines…, which opens their settings. Only with
 * another machine in `hosts.toml`: one alone has nothing to tell apart.
 * The dot stands apart from the buttons on the left (#4299).
 */
import { type ReactNode, useCallback, useContext } from "react"
import type { Battery, Named } from "@banda/contract/machines"
import { BatteryIcon } from "@banda/ui/components/battery-icon"
import { Button } from "@banda/ui/components/button"
import { MachineMark } from "@banda/ui/components/machine-icon"
import {
  Popover,
  PopoverClose,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { MENU_BUTTON, MENU_SEPARATOR } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import {
  awakeWords,
  batteryWords,
  HostsContext,
  notAnswered,
  otherBuild,
  type Shown,
  useHereNamed,
  useHosts,
  useNowOf,
} from "@banda/core/react"
import { PlayIcon, SettingsIcon } from "lucide-react"
import { useOpenUpdates } from "../../bar/update/heard"
import { useTurnsOn } from "../../calls/battery"
import {
  footWords,
  type Standing,
  standingOf,
  THIS_MACHINE,
} from "../../machines/words"
import { useOpen } from "./open"

/** Each dot's colour, by how its machine stands: out of reach it greys,
 * and only a sign-in or a refusal takes a call's colour. */
const DOT: Readonly<Record<Standing, string>> = {
  live: "bg-added",
  away: "bg-muted-foreground/50",
  asks: "bg-attention",
  refused: "bg-destructive",
}

/** What this machine says after its name. */
const HERE = "this"

/** How the machines stand together, by the one that most needs the
 * Person: one that refuses, one that asks, one out of reach; else live. */
const WORST: readonly Standing[] = ["refused", "asks", "away", "live"]
const together = (standings: readonly Standing[]): Standing =>
  WORST.find((standing) => standings.includes(standing)) ?? "live"

/** Whether a machine calls the Person: it asks to sign in, or refuses. */
const calls = (standing: Standing) =>
  standing === "asks" || standing === "refused"

export function MachinesPopover() {
  const hosts = useHosts()
  const here = useHereNamed() ?? THIS_MACHINE
  const open = useOpen()
  // How each stands, by the Window's one clock while one is away, drawn
  // again only as the words change: "live", "away 12m".
  const said = useNowOf(
    useCallback(
      (now: number) => hosts.map((host) => footWords(host, now)).join("\n"),
      [hosts]
    ),
    hosts.some((host) => host.away !== undefined)
  )
  if (hosts.length === 0) return null
  const words = said.split("\n")
  const standings = hosts.map((host) => standingOf(host.state))
  const standing = together(standings)
  // Only what calls the Person shows: one away is no matter.
  const call = calls(standing)
  const calling = standings.filter(calls).length
  const caller = hosts[standings.indexOf(standing)]
  const named = [
    `${here.name}, ${HERE}`,
    ...hosts.map((host, at) => `${host.named.name}, ${words[at]}`),
  ].join("; ")
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size={call ? "sm" : "icon-sm"}
            aria-label={`Machines: ${named}`}
            // The other machines, each as it stands: this one is here.
            title={hosts
              .map((host, at) => `${host.named.name} · ${words[at]}`)
              .join(", ")}
            data-machines=""
            // How they stand, away too, though the dot shows only a call.
            data-standing={standing}
            className={cn(
              "mr-auto text-muted-foreground",
              call && "max-w-40 gap-1.5",
              standing === "asks" && "text-attention",
              standing === "refused" && "text-destructive"
            )}
          />
        }
      >
        <Light standing={call ? standing : "live"} className="size-2" />
        {call && caller && (
          <span className="truncate">
            {caller.named.name} {standing}
            {calling > 1 && ` +${calling - 1}`}
          </span>
        )}
      </PopoverTrigger>
      <PopoverContent side="top" align="start" variant="menu">
        <PopoverTitle className="sr-only">Machines</PopoverTitle>
        <Row named={here} standing="live" words={HERE} />
        {hosts.map((host, at) => (
          <HostRow key={host.name} host={host} words={words[at]!} />
        ))}
        <div role="separator" className={MENU_SEPARATOR} />
        <PopoverClose
          className={MENU_BUTTON}
          onClick={() => open("settings.open", { link: "machines" })}
        >
          <SettingsIcon />
          Machines…
        </PopoverClose>
      </PopoverContent>
    </Popover>
  )
}

/** A dot, its colour easing as its machine goes and comes back. */
function Light({
  standing,
  className,
}: {
  standing: Standing
  className?: string
}) {
  return (
    <i
      aria-hidden
      className={cn(
        "size-1.5 shrink-0 rounded-full transition-colors duration-(--dur-slow) ease-(--ease)",
        DOT[standing],
        className
      )}
    />
  )
}

function HostRow({ host, words }: { host: Shown; words: string }) {
  const { name, named, state, power } = host
  const turns = useTurnsOn(name)
  const openUpdates = useOpenUpdates()
  return (
    <Row
      named={named}
      standing={standingOf(state)}
      host={name}
      words={
        state.state === "signin" ? (
          // A link opens in the system's browser, as every link of the page.
          <a
            href={state.url}
            target="_blank"
            rel="noreferrer"
            className="font-medium text-ring underline-offset-3 hover:underline"
          >
            Sign in to Tailscale
          </a>
        ) : otherBuild(state) ? (
          // Another build opens its updates (ADR 0115).
          <PopoverClose
            className="hover:text-foreground"
            onClick={() => openUpdates(name)}
          >
            {words}
          </PopoverClose>
        ) : (
          words
        )
      }
      why={whyOf(host)}
      start={state.state === "stopped" ? host : undefined}
    >
      {/* Its battery and why it is awake, while it is live: away, the last
          heard is no longer true. */}
      {state.state === "live" && power && (
        <>
          {power.battery && <BatteryFact battery={power.battery} />}
          <span>{awakeWords(power.awake, turns).short}</span>
        </>
      )}
    </Row>
  )
}

/** Why a machine stands as it does, in its words' tooltip: its builds
 * beside this window's, the link ended, it has not answered since 14:02,
 * or why Banda there refused. */
function whyOf({ state, stale, named, asOf }: Shown): string | undefined {
  switch (state.state) {
    case "live": {
      const other = otherBuild(state)
      return other && `${other}: ${named.name}'s updates`
    }
    case "away":
      return stale ? notAnswered(named, asOf) : state.why
    case "refused":
      return state.why
    case "stopped":
      return `Banda is stopped on ${named.name}`
    default:
      return undefined
  }
}

/** A machine's battery, its icon and its words (ADR 0097, decision 7). */
function BatteryFact({ battery }: { battery: Battery }) {
  return (
    <span className="flex items-center gap-1">
      <BatteryIcon battery={battery} />
      {batteryWords(battery)}
    </span>
  )
}

/** A machine in the popover: its dot, its icon and name, how it stands,
 * and its facts below. */
function Row({
  named,
  standing,
  words,
  why,
  host,
  start,
  children,
}: {
  named: Named
  standing: Standing
  words: ReactNode
  why?: string
  host?: string
  /** It is stopped: Start starts Banda there. */
  start?: Shown
  children?: ReactNode
}) {
  return (
    <div
      role="group"
      aria-label={named.name}
      data-machine={host ?? HERE}
      className="flex flex-col gap-0.5 px-2 py-1"
    >
      <div className="flex min-h-6 items-center gap-2">
        <Light standing={standing} />
        <MachineMark
          named={named}
          form="full"
          className="min-w-0 font-medium text-foreground [&_svg]:text-muted-foreground"
        />
        <span
          title={why}
          data-machine-words=""
          className="ml-auto min-w-0 truncate text-meta text-muted-foreground tabular-nums"
        >
          {words}
        </span>
        {start && <StartThere host={start} />}
      </div>
      {children && (
        <div className="flex flex-col gap-0.5 pl-3.5 text-meta text-muted-foreground">
          {children}
        </div>
      )}
    </div>
  )
}

function StartThere({ host }: { host: Shown }) {
  const kept = useContext(HostsContext)
  return (
    <Button
      variant="ghost"
      size="xs"
      // Its own inset is room enough from what stands before it.
      className="-my-1 -mr-1.5 -ml-1 shrink-0"
      onClick={() => kept.start(host.name)}
    >
      <PlayIcon />
      Start
    </Button>
  )
}
