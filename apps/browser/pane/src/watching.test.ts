import { readFileSync } from "node:fs"
import { join } from "node:path"
import type { Refusal } from "@banda/contract"
import type { Watched } from "@banda/contract/browser"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import {
  type Around,
  drives,
  fit,
  leftFor,
  NOT_YET,
  type Frame,
  gettingWords,
  type Looks,
  openedTab,
  overWords,
  placed,
  RESTS,
  takesActs,
  type Told,
  Watching,
} from "./watching"

test("a picture fits whole into its box, centred and never stretched", () => {
  // The Pane that set the layout fills its box.
  expect(fit({ width: 800, height: 600 }, { width: 800, height: 600 })).toEqual(
    { left: 0, top: 0, width: 800, height: 600, scale: 1 }
  )
  // A wider box has bars at its sides.
  expect(fit({ width: 400, height: 800 }, { width: 800, height: 400 })).toEqual(
    { left: 300, top: 0, width: 200, height: 400, scale: 0.5 }
  )
  // A taller one, above and below; a page laid out smaller shows larger.
  expect(
    fit({ width: 1280, height: 640 }, { width: 1600, height: 1000 })
  ).toEqual({ left: 0, top: 100, width: 1600, height: 800, scale: 1.25 })
  expect(fit({ width: 0, height: 600 }, { width: 800, height: 600 })).toBeNull()
  expect(fit({ width: 800, height: 600 }, { width: 800, height: 0 })).toBeNull()
})

test("the Agent's cursor is where its hands went, in the drawn picture", () => {
  const drawn = fit({ width: 400, height: 800 }, { width: 800, height: 400 })!
  expect(placed({ x: 0, y: 0 }, drawn)).toEqual({ x: 300, y: 0 })
  expect(placed({ x: 400, y: 800 }, drawn)).toEqual({ x: 500, y: 400 })
  expect(placed({ x: 100, y: 200 }, drawn)).toEqual({ x: 350, y: 100 })
})

const LOOKS: Looks = { width: 800, height: 600, scale: 2, phone: false }
const frame = (watch: number, at: number): Frame => ({
  kind: "frame",
  watch,
  frame: at,
  data: "",
  width: 800,
  height: 600,
})

/** A watch with a stream of the test's own: each one opened, with what
 * it hears and whether it was dropped. */
function watching({ turn = 7 as number | undefined } = {}) {
  const opened: {
    looks: Looks
    say: (said: Watched) => void
    end: (refusal?: Refusal) => void
    dropped: boolean
  }[] = []
  const acked: [number, number][] = []
  const told: Told[] = []
  const drawn: Frame[] = []
  const copied: string[] = []
  let draws = Promise.resolve()
  const around: Around = {
    open: (looks, say, end) => {
      const one = { looks, say, end, dropped: false }
      opened.push(one)
      return () => {
        one.dropped = true
      }
    },
    ack: (watch, at) => void acked.push([watch, at]),
    draw: (one) => {
      drawn.push(one)
      return draws
    },
    copied: (text) => void copied.push(text),
    tell: (now) => void told.push(now),
    turnOf: () => turn,
    later: (run, ms) => {
      const timer = setTimeout(run, ms)
      return () => clearTimeout(timer)
    },
  }
  return {
    watch: new Watching(around),
    opened,
    acked,
    told,
    drawn,
    copied,
    /** Holds every draw until the function it returns is called. */
    hold: () => {
      let done = () => {}
      draws = new Promise((resolve) => (done = resolve))
      return done
    },
  }
}

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

test("a watch opens when its Pane shows the tab, and is dropped when it does not", async () => {
  const { watch, opened } = watching()
  expect(opened).toHaveLength(0)
  watch.shown(LOOKS)
  expect(opened.map((one) => one.looks)).toEqual([LOOKS])
  // Shown again as it is: nothing new.
  watch.shown({ ...LOOKS })
  await vi.advanceTimersByTimeAsync(RESTS * 2)
  expect(opened).toHaveLength(1)
  // Nobody sees it: nothing streams.
  watch.hidden()
  expect(opened[0]!.dropped).toBe(true)
  // Shown again: another, at once.
  watch.shown(LOOKS)
  expect(opened).toHaveLength(2)
  expect(opened[1]!.dropped).toBe(false)
})

test("a new size opens one watch once it rests, and drops the old one then", async () => {
  const { watch, opened } = watching()
  watch.shown(LOOKS)
  // A drag of the Pane's edge: a size a frame.
  for (let width = 801; width <= 900; width++) {
    watch.shown({ ...LOOKS, width })
    await vi.advanceTimersByTimeAsync(16)
  }
  expect(opened).toHaveLength(1)
  expect(opened[0]!.dropped).toBe(false)
  await vi.advanceTimersByTimeAsync(RESTS)
  expect(opened.map((one) => one.looks.width)).toEqual([800, 900])
  expect(opened.map((one) => one.dropped)).toEqual([true, false])
  // Back at the size its watch has before it rested: none more.
  watch.shown({ ...LOOKS, width: 950 })
  watch.shown({ ...LOOKS, width: 900 })
  await vi.advanceTimersByTimeAsync(RESTS * 2)
  expect(opened).toHaveLength(2)
  // Hidden while a size rests: that one never opens.
  watch.shown({ ...LOOKS, width: 1000 })
  watch.hidden()
  await vi.advanceTimersByTimeAsync(RESTS * 2)
  expect(opened).toHaveLength(2)
})

test("a frame is acked once it is drawn, and never one of a watch dropped meanwhile", async () => {
  const { watch, opened, acked, told, drawn, hold } = watching()
  watch.shown(LOOKS)
  const done = hold()
  opened[0]!.say(frame(3, 1))
  await vi.advanceTimersByTimeAsync(0)
  expect(drawn).toHaveLength(1)
  expect(acked).toEqual([])
  expect(watch.told.phase).toBe("getting")
  done()
  await vi.advanceTimersByTimeAsync(0)
  expect(acked).toEqual([[3, 1]])
  expect(told.at(-1)!.phase).toBe("live")
  // One still being drawn as the Pane is hidden is not acked.
  const later = hold()
  opened[0]!.say(frame(3, 2))
  watch.hidden()
  later()
  await vi.advanceTimersByTimeAsync(0)
  expect(acked).toEqual([[3, 1]])
  // Nor is what a dropped stream still says heard.
  opened[0]!.say({ kind: "page", url: "https://late.test/", title: "Late" })
  expect(watch.told.url).toBe("")
})

test("it tells where the page is, who drives it and what its Task asks", () => {
  const { watch, opened } = watching({ turn: 7 })
  watch.shown(LOOKS)
  const [{ say }] = opened as [(typeof opened)[0]]
  say({ kind: "page", url: "https://a.test/", title: "A" })
  say({
    kind: "state",
    driver: { agent: "one", step: "Reading the page", at: { x: 1, y: 2 } },
    asks: null,
  })
  expect(watch.told).toMatchObject({
    phase: "getting",
    url: "https://a.test/",
    title: "A",
    driver: { agent: "one", step: "Reading the page", turn: 7 },
    asks: null,
  })
  say({
    kind: "state",
    driver: { agent: "one", step: "Reading the page" },
    asks: "a.test",
  })
  expect(watch.told.asks).toBe("a.test")
  // Where its history goes, once the machine says it (#3479).
  say({ kind: "page", url: "https://a.test/", title: "A", back: true })
  expect(watch.told).toMatchObject({ back: true, forward: undefined })
  // Why it did not open, until a page does (#2023).
  const failed = "ERR_CONNECTION_REFUSED"
  say({ kind: "page", url: "http://localhost:5173/", title: "", failed })
  expect(watch.told).toMatchObject({ url: "http://localhost:5173/", failed })
  say({ kind: "page", url: "http://localhost:5173/", title: "Up" })
  expect(watch.told.failed).toBeUndefined()
})

test("it tells the page's dialog, which the Person answers, and that it went (#3502)", () => {
  const { watch, opened } = watching()
  watch.shown(LOOKS)
  const [{ say }] = opened as [(typeof opened)[0]]
  expect(watch.told.dialog).toBeUndefined()
  const dialog = {
    id: "d1",
    kind: "prompt",
    message: "Name?",
    url: "https://a.test/",
    default_prompt: "Ada",
  }
  say({ kind: "state", driver: null, asks: null, dialog, watch: 4 })
  expect(watch.told.dialog).toEqual(dialog)
  // Before any frame: the Person answers it under that watch.
  expect(watch.watch).toBe(4)
  say({ kind: "state", driver: null, asks: null })
  expect(watch.told.dialog).toBeNull()
})

test("it tells the page's file chooser, which the Person gives files, and that it went (#3559)", () => {
  const { watch, opened } = watching()
  watch.shown(LOOKS)
  const [{ say }] = opened as [(typeof opened)[0]]
  expect(watch.told.chooser).toBeUndefined()
  const chooser = { id: "c1", multiple: true }
  say({ kind: "state", driver: null, asks: null, chooser, watch: 5 })
  expect(watch.told.chooser).toEqual(chooser)
  expect(watch.watch).toBe(5)
  say({ kind: "state", driver: null, asks: null })
  expect(watch.told.chooser).toBeNull()
})

test("it tells the files given the tab, until the tab is gone (#3678)", () => {
  const { watch, opened } = watching()
  watch.shown(LOOKS)
  const [{ say }] = opened as [(typeof opened)[0]]
  expect(watch.told.given).toBeUndefined()
  const given = [{ name: "a.png", path: "/given/1/j1/a.png" }]
  say({ kind: "state", driver: null, asks: null, given })
  expect(watch.told.given).toEqual(given)
  say({ kind: "ended", why: "closed", message: "" })
  expect(watch.told.given).toBeUndefined()
})

test("it tells what waits for the Person there: a stop, a handoff, the Question to answer", () => {
  const { watch, opened } = watching()
  watch.shown(LOOKS)
  const [{ say }] = opened as [(typeof opened)[0]]
  const driver = { agent: "one", step: "Reading the page" }
  say({
    kind: "state",
    driver,
    asks: "a.test",
    question: { thread: "t", ask: "q" },
  })
  expect(watch.told.question).toEqual({ thread: "t", ask: "q" })
  say({ kind: "state", driver, asks: null, stopped: "one" })
  expect(watch.told).toMatchObject({ question: undefined, stopped: "one" })
  say({
    kind: "state",
    driver,
    asks: null,
    handed: { agent: "one", why: "Sign in" },
  })
  expect(watch.told).toMatchObject({
    stopped: undefined,
    handed: { agent: "one", why: "Sign in" },
  })
})

test("it names its watch once a frame did, says whether one types in the page, and hands on what was copied", async () => {
  const { watch, opened, copied } = watching()
  watch.shown(LOOKS)
  expect(watch.watch).toBeUndefined()
  opened[0]!.say({ kind: "typing", on: true })
  opened[0]!.say(frame(3, 1))
  await vi.advanceTimersByTimeAsync(0)
  expect(watch.watch).toBe(3)
  expect(watch.told.typing).toBe(true)
  opened[0]!.say({ kind: "copied", text: "words" })
  expect(copied).toEqual(["words"])
  // A watch for a new size says so again before its first frame while
  // one still types there: the keyboard stays up between the two.
  watch.shown({ ...LOOKS, height: 300 })
  await vi.advanceTimersByTimeAsync(RESTS)
  expect(watch.watch).toBeUndefined()
  opened[1]!.say({ kind: "typing", on: true })
  opened[1]!.say(frame(4, 1))
  await vi.advanceTimersByTimeAsync(0)
  expect(watch.watch).toBe(4)
  expect(watch.told.typing).toBe(true)
  // One that says nothing of it has a page nobody types in.
  watch.shown(LOOKS)
  await vi.advanceTimersByTimeAsync(RESTS)
  opened[2]!.say(frame(5, 1))
  expect(watch.told.typing).toBe(false)
  opened[2]!.say({ kind: "typing", on: true })
  expect(watch.told.typing).toBe(true)
})

test("the pointer's shape is the page's, and the arrow again for a watch that says none (#2023)", async () => {
  const { watch, opened } = watching()
  watch.shown(LOOKS)
  opened[0]!.say({ kind: "typing", on: false, pointer: "pointer" })
  opened[0]!.say(frame(3, 1))
  await vi.advanceTimersByTimeAsync(0)
  expect(watch.told.pointer).toBe("pointer")
  opened[0]!.say({ kind: "typing", on: true, pointer: "text" })
  expect(watch.told).toMatchObject({ typing: true, pointer: "text" })
  // The focus alone moves, and the shape stays.
  opened[0]!.say({ kind: "typing", on: false })
  expect(watch.told).toMatchObject({ typing: false, pointer: "text" })
  // A watch for a new size says it again before its first frame, unless
  // it is the arrow.
  watch.shown({ ...LOOKS, height: 300 })
  await vi.advanceTimersByTimeAsync(RESTS)
  opened[1]!.say(frame(4, 1))
  await vi.advanceTimersByTimeAsync(0)
  expect(watch.told.pointer).toBeUndefined()
})

test("a tab that closed is over: it says why, and is not asked for again", () => {
  const closed = watching()
  closed.watch.shown(LOOKS)
  closed.opened[0]!.say({ kind: "ended", why: "closed", message: "" })
  expect(closed.watch.told).toMatchObject({ phase: "closed", driver: null })
  expect(closed.opened[0]!.dropped).toBe(true)
  closed.watch.shown({ ...LOOKS, width: 900 })
  expect(closed.opened).toHaveLength(1)

  // One the machine has no more, as after its engine restarted.
  const gone = watching()
  gone.watch.shown(LOOKS)
  gone.opened[0]!.end({ code: "not_found", message: "There is no tab 7." })
  expect(gone.watch.told.phase).toBe("closed")

  const refused = watching()
  refused.watch.shown(LOOKS)
  refused.opened[0]!.end({
    code: "conflict",
    message: "Tab 7 is in the window.",
  })
  expect(refused.watch.told).toMatchObject({
    phase: "refused",
    refused: "Tab 7 is in the window.",
  })
})

test("an Agent drives a tab only while the turn of its last step runs", () => {
  const driver = { agent: "one", step: "Reading the page", turn: 7 }
  expect(drives(driver, 7)).toBe(true)
  // Its turn ended, or another began: the machine still names it.
  expect(drives(driver, undefined)).toBe(false)
  expect(drives(driver, 8)).toBe(false)
  // It stepped with no turn running, as far as the window knew.
  expect(drives({ ...driver, turn: undefined }, undefined)).toBe(false)
  expect(drives(null, 7)).toBe(false)
})

test("the words name the machine", () => {
  const told = (phase: Told["phase"], refused?: string): Told => ({
    phase,
    url: "",
    title: "",
    driver: null,
    asks: null,
    typing: false,
    refused,
  })
  expect(gettingWords("arc")).toBe("Getting the page from arc")
  expect(overWords(told("closed"), "arc")).toBe("This tab was closed on arc.")
  expect(overWords(told("stopped"), "arc")).toBe(
    "The browser on arc stopped, and this tab closed with it."
  )
  expect(overWords(told("refused", "Why."), "arc")).toBe("Why.")
  expect(overWords(told("refused"), "arc")).toBe("arc does not show this tab.")
  expect(overWords(told("live"), "arc")).toBeUndefined()
  expect(overWords(told("getting"), "arc")).toBeUndefined()
})

test("browser_open's answer names the tab it opened, in the engine part's words", () => {
  expect(
    openedTab(
      'Opened tab 100001. Tab 100001 shows https://a.test/, titled "A".'
    )
  ).toBe(100001)
  expect(openedTab("Went to the address. Tab 100001 shows x.")).toBeUndefined()
  expect(openedTab("")).toBeUndefined()
  // The engine part writes them: `open`, in its lib.rs.
  const engine = readFileSync(
    join(import.meta.dirname, "../../engine/src/lib.rs"),
    "utf8"
  )
  expect(engine).toContain('format!("Opened tab {}.", shown.tab)')
})

test("a tab its Agent left for another, as the machine's list says it, is driven by none; a list that says nothing of it, as an older machine's, leaves it to the watch (#4268)", () => {
  const listed = (here: boolean | undefined, agent = "a1") => [
    {
      id: 100001,
      url: "https://a.test/",
      title: "A",
      driven: false,
      lent: false,
      place: "machine" as const,
      driving: { agent, step: "Reading the page" },
      ...(here !== undefined && { here }),
    },
  ]
  expect(leftFor(listed(false), 100001, "a1")).toBe(true)
  expect(leftFor(listed(true), 100001, "a1")).toBe(false)
  // Another Agent's, an older machine's list, or no list yet.
  expect(leftFor(listed(false, "a2"), 100001, "a1")).toBe(false)
  expect(leftFor(listed(undefined), 100001, "a1")).toBe(false)
  expect(leftFor([], 100001, "a1")).toBe(false)
})

test("a tab shown again takes no click or key over its kept picture until its watch is live; a page that failed or a machine away takes none either (#4696)", () => {
  const getting = { ...NOT_YET }
  const live: Told = { ...NOT_YET, phase: "live" }
  // The kept picture stands while the watch gets its first frame.
  expect(takesActs(getting, false, true)).toBe(false)
  // Its own first frame came.
  expect(takesActs(live, false, true)).toBe(true)
  expect(takesActs(live, false, false)).toBe(false)
  expect(
    takesActs({ ...live, failed: "ERR_NAME_NOT_RESOLVED" }, false, true)
  ).toBe(false)
  expect(takesActs(live, true, true)).toBe(false)
})
