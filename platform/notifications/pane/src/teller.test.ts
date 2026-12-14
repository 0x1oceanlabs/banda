import type { Notify } from "@banda/contract/look"
import { toast } from "@banda/ui/components/sonner"
import { type Here, Store } from "@banda/core/react"
import type { Thing, WindowApi } from "@banda/ui/module"
import type { Call, Listed, Lists } from "@banda/ui/pane"
import { DEFAULT_SOUND } from "@banda/ui/sound"
import { callsOf } from "@banda/ui/status"
import { afterEach, expect, test, vi } from "vitest"
import { GATHER } from "./sound"
import { startTelling } from "./teller"

const NOTIFY: Notify = {
  system: "away",
  window: "out-of-sight",
  detail: true,
  quiet: "desktop",
  done: true,
  asking: true,
  failed: true,
  problems: true,
}

const done = (id: string): Listed => ({
  id,
  title: id,
  mark: "done",
  changed: 0,
  pane: { kind: "agents.task", args: { thread: id } },
})

/** Here, the Window in front, with the Pane in focus showing `subject`. */
const at = (subject: string): Here => ({
  front: true,
  sidebar: false,
  workspace: { id: "w", project: "p" },
  pane: { id: subject, project: "p", subject },
  project: "p",
  starts: "p",
})

/**
 * A Window as the teller asks it, in front, listing `first`, its Pane in
 * focus showing nothing that calls. Its sight is Here's alone: the
 * focused Pane's thing is looked at, any other is in the window. `say`
 * lists `lists` and what calls in them, with the Panes that call and are
 * no Task, `beside`, as the Window does after each change.
 */
function fakeWindow(first: Lists = { p: [] }, over: object = {}) {
  vi.useFakeTimers()
  vi.stubGlobal("document", {
    addEventListener: () => {},
    removeEventListener: () => {},
  })
  vi.stubGlobal("requestAnimationFrame", (run: () => void) => run())
  const items = new Store<Lists>(first)
  const calls = new Store<readonly Call[]>(callsOf(first))
  const here = new Store<Here>(at("elsewhere"))
  const sight = (thing?: Thing) =>
    thing && here.get().pane?.subject === thing.about ? "looking" : "in-window"
  const window = {
    items,
    calls,
    here,
    sight,
    look: () => ({ notify: NOTIFY, sound: DEFAULT_SOUND }),
    quiet: () => false,
    elsewhere: () => false,
    projects: () => [],
    run: () => {},
    ...over,
  } as unknown as WindowApi
  const say = (lists: Lists, beside: Lists = {}) => {
    items.set(lists)
    calls.set([...callsOf(lists), ...callsOf(beside)])
  }
  return { window, here, say }
}

/** The toasts up, by their keys. */
const toasts = () => toast.getToasts().map((one) => one.id)

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

test("a call the Person looks at while it gathers is not told, though they look away before the moment ends", async () => {
  const { window, here, say } = fakeWindow()
  const teller = startTelling(window)

  // A Thread ends. Alt+U goes to it and, within the moment calls
  // gather, on to the next, as the Tiling draws each before the engine
  // answers (#903): it is not told.
  say({ p: [done("t1")] })
  here.set(at("t1"))
  here.set(at("t2"))
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])

  // One the Person never looks at is.
  say({ p: [done("t1"), done("t3")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t3"])
  teller.stop()
  toast.dismiss()
})

// ADR 0161, decision 1: a terminal's call goes the road a Task's does.
test("a Pane that calls and is no Task, as a terminal, is told as a Task is, and not while the Person looks at it", async () => {
  const { window, here, say } = fakeWindow()
  const teller = startTelling(window)
  const rang: Lists = {
    p: [
      {
        ...done("term"),
        task: false,
        mark: "asking",
        calls: "rang the bell",
        pane: { kind: "terminal.terminal", args: { terminal: "term" } },
      },
    ],
  }

  say({ p: [] }, rang)
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:term"])
  // Seen, its engine lists it no more: its toast goes.
  say({ p: [] })
  expect(toasts()).toEqual([])

  // A bell rung under the Person's eyes is told nowhere.
  here.set(at("term"))
  say({ p: [] }, rang)
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])

  // One seen in a window of its own stops calling while it gathers: it
  // is told nowhere either.
  here.set(at("elsewhere"))
  say({ p: [] })
  say({ p: [] }, rang)
  say({ p: [] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])
  teller.stop()
  toast.dismiss()
})

// ADR 0098, decision 21: while Quiet is on, a Thread that ends is told
// nowhere, and a module's news neither; as Quiet ends nothing is played
// back, and the next call is told as ever.
test("while Quiet is on nothing is told, and as it ends nothing is played back", async () => {
  let quiet = true
  const { window, say } = fakeWindow({ p: [] }, { quiet: () => quiet })
  const teller = startTelling(window)

  say({ p: [done("t1")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  await teller.told({
    key: "problems",
    kind: "failed",
    title: "Broke",
    buttons: [],
  })
  expect(toasts()).toEqual([])

  // Quiet ends just after a call came: it is not told then either.
  say({ p: [done("t1"), done("t2")] })
  quiet = false
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])

  say({ p: [done("t1"), done("t2"), done("t3")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t3"])
  teller.stop()
  toast.dismiss()
})

// ADR 0098, decision 18: what a machine out of reach did meanwhile comes
// in one list as it is heard again, and is told of nowhere; what it does
// after that is told as ever.
test("a machine back from away updates its calls silently, and what comes after is told", async () => {
  const working = (id: string): Listed => ({
    ...done(id),
    mark: "working",
    host: "arc",
  })
  const { window, say } = fakeWindow({ r: [working("t1"), working("t2")] })
  const teller = startTelling(window)
  const away = (one: Listed): Listed => ({ ...one, away: true })
  // Why it tells nothing, said where only a window test keeps it (#1703).
  const said = vi.spyOn(console, "debug").mockImplementation(() => {})

  // arc goes away; back, both ended while it was away: nothing is told.
  say({ r: [away(working("t1")), away(working("t2"))] })
  say({
    r: [
      { ...done("t1"), host: "arc" },
      { ...done("t2"), host: "arc" },
    ],
  })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])

  // The next that ends there is told.
  say({
    r: [
      { ...done("t1"), host: "arc" },
      { ...done("t2"), host: "arc" },
      { ...done("t3"), host: "arc" },
    ],
  })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["r:t3"])
  expect(said.mock.calls.flat()).toEqual([
    "banda: teller: not told, arc was away r:t1",
    "banda: teller: not told, arc was away r:t2",
    "banda: teller: toasted r:t3",
  ])
  teller.stop()
  toast.dismiss()
})
