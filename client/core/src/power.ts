/**
 * What a machine says of its power, and the words for it, as the
 * Window's hosts hear it (`KeptHosts`): whether it is awake and why, and
 * its battery.
 */
import type { Engine } from "@banda/contract"
import {
  type AwakeWhy,
  type Battery,
  MACHINE_POWER,
  type Power,
} from "@banda/contract/machines"

/** Hears `machine.power` on `engine`: a stream of the machine's that
 * the contract's methods do not list, as `machine.named` is. The cup on
 * the Bar hears this machine's so. */
export function hearPower(
  engine: Engine,
  onPiece: (said: unknown) => void,
  onEnd: () => void
): () => void {
  const hear = engine.stream.bind(engine) as unknown as (
    project: undefined,
    method: string,
    params: object,
    onPiece: (piece: unknown) => void,
    onEnd: () => void
  ) => () => void
  return hear(undefined, MACHINE_POWER, {}, onPiece, onEnd)
}

/** Whether `said` is one of the whys a machine is held awake for. */
const isWhy = (said: unknown): said is AwakeWhy =>
  said === "working" || said === "by-hand" || said === "plugged-in"

/** A whole number from `least` to `most`, if `said` is one. */
const whole = (said: unknown, least: number, most: number) =>
  typeof said === "number" &&
  Number.isInteger(said) &&
  said >= least &&
  said <= most
    ? said
    : undefined

/**
 * What another machine says of its power, as the page takes it (ADR
 * 0097, decision 6): a battery only where each word of it is one, its
 * percent from 0 to 100 and its time in whole minutes, else none; a why
 * only of those this window knows, else none.
 */
export function cleanPower(said: unknown): Power {
  const { battery, awake } = (
    typeof said === "object" && said !== null ? said : {}
  ) as { battery?: unknown; awake?: unknown }
  const why = isWhy(awake) ? awake : null
  if (typeof battery !== "object" || battery === null) return { awake: why }
  const { percent, charging, on_power, left } = battery as Record<
    string,
    unknown
  >
  const at = whole(percent, 0, 100)
  const time = whole(left, 0, 100 * 60)
  if (
    at === undefined ||
    typeof charging !== "boolean" ||
    typeof on_power !== "boolean"
  )
    return { awake: why }
  return {
    battery: {
      percent: at,
      charging,
      on_power,
      ...(time !== undefined && { left: time }),
    },
    awake: why,
  }
}

/** Minutes as a clock says a time left: `2:02`. */
const hoursOf = (minutes: number) =>
  `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")}`

/** Whether a battery is on battery, not on power: what the warning and
 * its icon read. */
export const onBattery = (battery: Battery): boolean =>
  !battery.on_power && !battery.charging

/**
 * Another machine's battery in full, as Settings, its hover and the
 * warning say it (ADR 0097, decision 7): "42% · on battery · 2:02 left",
 * "67% · charging · 0:48 to full", "80% · on power". A time its system
 * does not know yet is left out, and so is one on power while it does not
 * charge.
 */
export function batteryWords(battery: Battery): string {
  const { percent, charging, left } = battery
  const state = charging
    ? "charging"
    : onBattery(battery)
      ? "on battery"
      : "on power"
  const time =
    left === undefined || state === "on power"
      ? []
      : [`${hoursOf(left)} ${charging ? "to full" : "left"}`]
  return [`${percent}%`, state, ...time].join(" · ")
}

/** How many Agents work on a machine, with their verb: "1 Agent
 * works", "2 Agents work". */
export const agentsWork = (working: number): string =>
  working === 1 ? "1 Agent works" : `${working} Agents work`

/**
 * Why another machine is awake now, by what it says (`Power.awake`) and
 * how many of its Agents' Turns run in this window's lists (ADR 0097,
 * decision 7): as Settings says it under its Battery line, "Kept awake:
 * 2 Agents work there.", and as its hover says it beside Awake, "While 2
 * Agents work there". Held for Agents with none running, it is the 10
 * minutes after its last Turn. A window that has none of its lists
 * (`undefined`), as a popped-out one, says neither.
 */
export function awakeWords(
  awake: AwakeWhy | null,
  working: number | undefined
): { line: string; short: string } {
  switch (awake) {
    case "working":
      return working === undefined
        ? {
            line: "Kept awake: for its Agents.",
            short: "For its Agents",
          }
        : working > 0
          ? {
              line: `Kept awake: ${agentsWork(working)} there.`,
              short: `While ${agentsWork(working)} there`,
            }
          : {
              line: "Kept awake: for 10 minutes after its last Turn.",
              short: "For 10 minutes after its last Turn",
            }
    case "by-hand":
      return {
        line: "Kept awake: by hand, on that machine.",
        short: "Kept awake by hand, on that machine",
      }
    case "plugged-in":
      return {
        line: "Kept awake: plugged in, its switch on.",
        short: "While plugged in, its switch on",
      }
    default:
      return {
        line: "Sleeps by itself when idle.",
        short: "Sleeps by itself when idle",
      }
  }
}
