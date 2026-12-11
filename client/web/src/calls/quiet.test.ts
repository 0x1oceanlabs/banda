import { afterEach, expect, test, vi } from "vitest"
import type { Quieted } from "@banda/contract/network"
import {
  type CarriedPart,
  carriedLine,
  choicesAt,
  nineAfter,
  quietAt,
  type QuietEngine,
  quietOf,
  Quieting,
  quietWords,
  untilOf,
} from "./quiet"

afterEach(() => {
  vi.useRealTimers()
})

const MINUTE = 60_000
/** Wednesday 11 November 2026, at `hour:minute` by the local clock. */
const at = (hour: number, minute = 0, day = 11) =>
  new Date(2026, 10, day, hour, minute).getTime()

/** An engine that keeps the Person's Quiet, as `network.quiet` and
 * `network.quieted` do, and a page's root. */
function engine() {
  const said = new Set<string>()
  let kept: Quieted = { quiet: null, here_only: false }
  const hearing = new Set<(piece: Quieted) => void>()
  const asked: (number | null)[] = []
  const tell = (now: Quieted) => {
    kept = now
    for (const hear of hearing) hear(now)
  }
  return {
    said,
    asked,
    /** Another window, tab or machine set it. */
    tell,
    engine: {
      stream: ((
        _: unknown,
        __: unknown,
        ___: unknown,
        hear: (piece: Quieted) => void
      ) => {
        hearing.add(hear)
        hear(kept)
        return () => hearing.delete(hear)
      }) as unknown as QuietEngine["stream"],
      command: ((_: unknown, { until }: { until: number | null }) => {
        asked.push(until)
        const now: Quieted = {
          quiet: { until, at: Date.now() },
          here_only: false,
        }
        tell(now)
        return Promise.resolve(now)
      }) as unknown as QuietEngine["command"],
    },
    root: {
      toggleAttribute: (name: string, on?: boolean) => {
        if (on) said.add(name)
        else said.delete(name)
        return Boolean(on)
      },
    },
  }
}

test("Quiet until a time is on before it, and off from it", () => {
  const now = at(14)
  expect(quietAt("on", now)).toBe(true)
  expect(quietAt("off", now)).toBe(false)
  expect(quietAt(now + 1, now)).toBe(true)
  expect(quietAt(now, now)).toBe(false)
  // As the engine says it: past its time, or turned off, it is off.
  expect(quietOf({ until: null, at: now }, now)).toBe("on")
  expect(quietOf({ until: now + MINUTE, at: now }, now)).toBe(now + MINUTE)
  expect(quietOf({ until: now - MINUTE, at: now - 2 * MINUTE }, now)).toBe(
    "off"
  )
  expect(quietOf({ until: 0, at: now - MINUTE }, now)).toBe("off")
  expect(quietOf(null, now)).toBe("off")
  // And what the window asks the engine for each.
  expect(untilOf("on")).toBe(null)
  expect(untilOf("off")).toBe(0)
  expect(untilOf(now + MINUTE)).toBe(now + MINUTE)
})

test("the bell offers 30 minutes, an hour, until 9:00 by the local clock, and until turned off", () => {
  const afternoon = at(14, 20)
  expect(choicesAt(afternoon)).toEqual([
    { words: "30 minutes", quiet: at(14, 50) },
    { words: "1 hour", quiet: at(15, 20) },
    { words: "Until tomorrow 9:00", quiet: at(9, 0, 12) },
    { words: "Until I turn it off", quiet: "on" },
  ])
  // Before 9:00 it is this morning's 9:00.
  expect(choicesAt(at(2, 30))[2]).toEqual({
    words: "Until 9:00",
    quiet: at(9),
  })
  expect(nineAfter(at(8, 59))).toBe(at(9))
  expect(nineAfter(at(9))).toBe(at(9, 0, 12))
  // A month's last day goes on to the next month's first.
  expect(nineAfter(new Date(2026, 10, 30, 22).getTime())).toBe(
    new Date(2026, 11, 1, 9).getTime()
  )
  // Its words: the time it ends, its day too when not today.
  expect(quietWords(at(14, 50), afternoon)).toBe("Quiet until 14:50")
  expect(quietWords("on", afternoon)).toBe("Quiet")
  expect(quietWords("off", afternoon)).toBe("Quiet")
  expect(quietWords(at(9, 0, 12), afternoon)).toMatch(/^Quiet until \w+ 9:00$/)
})

test("Quiet ends on its time: the page says it no more, and its end asks the engine nothing", () => {
  vi.useFakeTimers({ now: at(14) })
  const { said, asked, engine: on, root } = engine()
  const quiet = new Quieting()
  const stop = quiet.follow(root, on)
  expect(quiet.get()).toBe("off")
  const heard = vi.fn()
  quiet.subscribe(heard)

  quiet.turn(at(14, 30))
  expect(quiet.on()).toBe(true)
  expect(said.has("data-quiet")).toBe(true)
  expect(asked).toEqual([at(14, 30)])
  expect(heard).toHaveBeenCalledTimes(1)

  vi.advanceTimersByTime(30 * MINUTE - 1)
  expect(quiet.on()).toBe(true)
  vi.advanceTimersByTime(1)
  expect(quiet.get()).toBe("off")
  expect(said.has("data-quiet")).toBe(false)
  expect(asked).toHaveLength(1)
  expect(heard).toHaveBeenCalledTimes(2)

  // Until turned off, it lasts, and Turn off ends it.
  quiet.turn("on")
  vi.advanceTimersByTime(48 * 60 * MINUTE)
  expect(quiet.get()).toBe("on")
  quiet.turn("off")
  expect(said.has("data-quiet")).toBe(false)
  expect(asked).toEqual([at(14, 30), null, 0])
  stop()
})

test("a machine asleep past Quiet's end turns it off within a minute of waking", () => {
  vi.useFakeTimers({ now: at(14) })
  const { said, engine: on, root } = engine()
  const quiet = new Quieting()
  quiet.follow(root, on)
  quiet.turn(at(14, 30))
  // Two hours asleep, which no timer counts.
  vi.setSystemTime(at(16))
  expect(quiet.on()).toBe(false)
  vi.advanceTimersByTime(MINUTE)
  expect(quiet.get()).toBe("off")
  expect(said.has("data-quiet")).toBe(false)
})

test("the window says the Quiet another window, tab or machine set, and one held here alone", () => {
  vi.useFakeTimers({ now: at(14) })
  const { said, tell, engine: on, root } = engine()
  tell({ quiet: { until: at(15), at: at(13) }, here_only: false })
  const quiet = new Quieting()
  quiet.follow(root, on)
  expect(quiet.get()).toBe(at(15))
  expect(said.has("data-quiet")).toBe(true)

  // Another machine turns it off, then on until turned off, here alone.
  tell({ quiet: { until: 0, at: at(14) }, here_only: false })
  expect(quiet.get()).toBe("off")
  expect(said.has("data-quiet")).toBe(false)
  tell({ quiet: { until: null, at: at(14) }, here_only: true })
  expect(quiet.get()).toBe("on")
  expect(quiet.said.get().here_only).toBe(true)
})

test("a turn the engine refuses gives way to what the engine said last", async () => {
  vi.useFakeTimers({ now: at(14) })
  const { said, engine: on, root } = engine()
  const quiet = new Quieting()
  quiet.follow(root, {
    ...on,
    command: (() =>
      Promise.reject(
        new Error("refused")
      )) as unknown as QuietEngine["command"],
  })
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
  quiet.turn("on")
  expect(quiet.get()).toBe("on")
  await vi.runAllTimersAsync()
  expect(quiet.get()).toBe("off")
  expect(said.has("data-quiet")).toBe(false)
  expect(warn).toHaveBeenCalled()
  warn.mockRestore()
})

/** The line as text, each machine's name in brackets. */
const read = (parts: CarriedPart[]) =>
  parts
    .map((part) => (typeof part === "string" ? part : `[${part.name}]`))
    .join("")

test("the line says where Quiet holds beyond this machine, and why not where it does not (#2867, variant A)", () => {
  expect(carriedLine([])).toEqual([])
  expect(
    read(carriedLine([{ machine: "team", carry: { stands: "holds" } }]))
  ).toBe("Quiet here and on [team].")
  expect(
    read(
      carriedLine([
        { machine: "team", carry: { stands: "holds" } },
        { machine: "lab", carry: { stands: "holds" } },
        { machine: "studio", carry: { stands: "missed" } },
      ])
    )
  ).toBe(
    "Quiet here and on [team] and [lab]. [studio] is away: it goes quiet when it is back."
  )
  expect(
    read(
      carriedLine([
        { machine: "team", carry: { stands: "missed" } },
        { machine: "studio", carry: { stands: "missed" } },
      ])
    )
  ).toBe(
    "Quiet here. [team] and [studio] are away: they go quiet when they are back."
  )
  expect(
    read(
      carriedLine([
        {
          machine: "team",
          carry: {
            stands: "refused",
            words: "Its Banda is older than this one",
          },
        },
        { machine: "box", carry: { stands: "later" } },
        {
          machine: "old",
          carry: { stands: "refused", words: "This device is not a member." },
        },
        { machine: "odd", carry: { stands: "refused", words: " " } },
      ])
    )
  ).toBe(
    "Quiet here. [box] keeps its own Quiet, set there later. [team] did not take it. Its Banda is older than this one. [old] did not take it. This device is not a member. [odd] did not take it."
  )
})
