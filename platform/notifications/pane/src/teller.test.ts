import type { Notify } from "@banda/contract/look"
import type { Said, Tell } from "@banda/contract/notifications"
import { toast } from "@banda/ui/components/sonner"
import { type Here, Store } from "@banda/core/react"
import type { Thing, WindowApi } from "@banda/ui/module"
import type { Call, Listed, Lists } from "@banda/ui/pane"
import { DEFAULT_SOUND } from "@banda/ui/sound"
import { callsOf } from "@banda/ui/status"
import { afterEach, expect, test, vi } from "vitest"
import type { Desktop } from "./desktop"
import { GATHER } from "./sound"
import { startTelling } from "./teller"
import { WAITS } from "./words"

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
    telling: { decides: () => false, hear: () => () => {} },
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

/** Machines that say what to tell of, those of `hosts`, and what says
 * something as one does. */
function fakeTelling(...hosts: (string | undefined)[]) {
  const heard = new Set<(said: Said) => void>()
  const says = (said: Said) => {
    for (const one of heard) one(said)
  }
  return {
    hosts,
    telling: {
      decides: (host?: string) => hosts.includes(host),
      hear: (one: (said: Said) => void) => {
        heard.add(one)
        return () => void heard.delete(one)
      },
    },
    says,
    word: (task: string, chime: Tell["chime"] = "done") =>
      says({ tell: [{ task, chime }] }),
  }
}

/** A Task that is done, as its engine says it stands. */
const stood = (id: string, over: Partial<Listed> = {}): Listed => ({
  ...done(id),
  stands: { stand: "turn", calls: "done" },
  ...over,
})

/** A Task at work, as its engine says it stands. */
const atWork = (id: string, over: Partial<Listed> = {}) =>
  stood(id, { mark: "working", stands: { stand: "working" }, ...over })

// ADR 0196, decision 3.
test("a Task of a machine that decides is told on its word alone, once, whichever of the word and the list comes first", async () => {
  const { telling, word } = fakeTelling(undefined)
  const { window, say } = fakeWindow({ p: [] }, { telling })
  const teller = startTelling(window)

  // Listed, with no word: not told, as while another device tells it.
  say({ p: [stood("t1")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])
  // Its word comes after.
  word("t1")
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1"])
  toast.dismiss()

  // The word first: it waits for the list. A list of another call of the
  // Task is an older one, and not what it tells of.
  word("t2", "failed")
  await vi.advanceTimersByTimeAsync(GATHER)
  say({ p: [stood("t1"), stood("t2")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])
  const failed = stood("t2", {
    mark: "failed",
    stands: { stand: "turn", calls: "failed" },
  })
  say({ p: [stood("t1"), failed] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t2"])
  toast.dismiss()
  // Told once: the list again says nothing.
  say({ p: [stood("t1"), { ...failed, title: "Renamed" }] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])

  // It is done again, and the word comes while the list has the call
  // before: it waits for the new one.
  word("t1")
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])
  say({ p: [stood("t1", { mark: "working", stands: undefined }), failed] })
  say({ p: [stood("t1"), failed] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1"])
  toast.dismiss()
  teller.stop()
})

test("a word whose call does not come in time is dropped", async () => {
  const { telling, word } = fakeTelling(undefined)
  const { window, say } = fakeWindow({ p: [] }, { telling })
  const teller = startTelling(window)
  word("t1")
  await vi.advanceTimersByTimeAsync(WAITS)
  say({ p: [stood("t1")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])
  teller.stop()
})

test("a Task that fails while the engine starts again is told once, whichever of its list and its machine comes first", async () => {
  const { hosts, telling, says, word } = fakeTelling(undefined)
  // Both at work as it stops.
  const { window, say } = fakeWindow(
    { p: [atWork("t1"), atWork("t2")] },
    { telling }
  )
  const teller = startTelling(window)
  const failed = (id: string) =>
    stood(id, { mark: "failed", stands: { stand: "turn", calls: "failed" } })

  // The machine first: it called already as the window came, so the
  // machine says no word of it.
  hosts.length = 0
  hosts.push(undefined)
  says({ calling: [{ task: "t1", chime: "failed" }] })
  say({ p: [failed("t1"), atWork("t2")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1"])
  toast.dismiss()

  // The list first, with the machine not heard yet. A word of it all the
  // same tells nothing twice.
  hosts.length = 0
  say({ p: [failed("t1"), failed("t2")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t2"])
  toast.dismiss()
  hosts.push(undefined)
  says({
    calling: ["t1", "t2"].map((task) => ({ task, chime: "failed" })),
  })
  word("t2", "failed")
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])
  teller.stop()
})

// #3728: the first App to list a Project listed no Task, so the Agents'
// list, which comes next, was not the Project's first.
test("on a device that opens Banda for the first time, what called already is told of nowhere, whichever of the list and its machine comes first", async () => {
  const { hosts, telling, says, word } = fakeTelling()
  const { window, say } = fakeWindow({}, { telling })
  const teller = startTelling(window)

  // The list first. What calls next is told of, though its machine is not
  // heard yet and the Task is new.
  say({ p: [] })
  say({ p: [stood("t1")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])
  const p = [stood("t1"), stood("t2")]
  say({ p })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t2"])
  toast.dismiss()

  // The machine first, in a Project listed later.
  hosts.push(undefined)
  says({ calling: [{ task: "t3", chime: "done" }] })
  say({ p, q: [] })
  say({ p, q: [stood("t3")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual([])

  // A new Project's first call is news, as its machine says it is.
  word("t4")
  say({ p, q: [stood("t3")], new: [stood("t4")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["new:t4"])
  teller.stop()
  toast.dismiss()
})

// #3760, Roma's word: a second Question is told of as it is asked.
test("each Question of a Task is told of as it is asked, by a toast of its own that goes as it is answered", async () => {
  const { telling, says } = fakeTelling(undefined)
  const { window, here, say } = fakeWindow({ p: [] }, { telling })
  const teller = startTelling(window)
  const word = (by: string) =>
    says({ tell: [{ task: "t1", chime: "asking", by }] })
  /** The Task asking each of `asks`, its engine's word naming `by`. */
  const asking = (asks: string[], by = asks[0]) => ({
    p: [
      stood("t1", {
        mark: "asking",
        stands: { stand: "turn", calls: "asking", by },
        asks: asks.map((by) => ({ by, calls: `${by}?` })),
      }),
    ],
  })

  say(asking(["one"]))
  word("one")
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1:one"])

  // The word and the list of the second come in either order.
  word("two")
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1:one"])
  say(asking(["one", "two"]))
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(new Set(toasts())).toEqual(new Set(["p:t1:one", "p:t1:two"]))

  // The first is answered: its toast goes, and the second's stays, with
  // nothing told anew. The list says so a moment before its engine's word.
  const told = vi.spyOn(console, "debug").mockImplementation(() => {})
  say(asking(["two"], "one"))
  say(asking(["two"]))
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1:two"])
  expect(told.mock.calls.flat()).toEqual([
    "banda: teller: toast withdrawn p:t1:one",
  ])

  // Looking at the Task takes back all it asks.
  say(asking(["two", "three"]))
  word("three")
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toHaveLength(2)
  here.set(at("t1"))
  expect(toasts()).toEqual([])
  teller.stop()
  toast.dismiss()
})

test("a Task done while its tab waits is told of as the tab waits no more", async () => {
  const { telling, word } = fakeTelling(undefined)
  const { window, say } = fakeWindow({ p: [] }, { telling })
  const teller = startTelling(window)
  // `folded` lets go of where its engine says it stands.
  say({ p: [stood("t1", { mark: "asking", stands: undefined })] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1"])
  toast.dismiss()
  word("t1")
  await vi.advanceTimersByTimeAsync(WAITS)
  expect(toasts()).toEqual([])
  say({ p: [stood("t1")] })
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(toasts()).toEqual(["p:t1"])
  teller.stop()
  toast.dismiss()
})

// Decision 4, and decision 8 with what it says of a tab that waits.
test("an older machine's Task, a terminal and a Task by its tab that waits are told by the window itself", async () => {
  const { telling } = fakeTelling(undefined)
  const { window, say } = fakeWindow(
    { p: [], r: [atWork("old", { host: "arc" })] },
    { telling }
  )
  const teller = startTelling(window)
  const terminal = { ...done("term"), task: false as const }
  say(
    {
      // `folded` lets go of where its engine says it stands.
      p: [stood("t1"), stood("tab", { mark: "asking", stands: undefined })],
      r: [stood("old", { mark: "failed", host: "arc" })],
    },
    { p: [terminal] }
  )
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(new Set(toasts())).toEqual(new Set(["p:tab", "r:old", "p:term"]))
  teller.stop()
  toast.dismiss()
})

test("where the Person looks elsewhere silences what the window decides, and no word of a machine's; Quiet silences both", async () => {
  let quiet = false
  const shown: string[] = []
  const { telling, word } = fakeTelling(undefined)
  const { window, say } = fakeWindow(
    { p: [] },
    {
      telling,
      elsewhere: () => true,
      quiet: () => quiet,
      sight: () => "away",
    }
  )
  // The notice's icon is drawn in the look's colours.
  vi.stubGlobal("getComputedStyle", () => ({ getPropertyValue: () => "" }))
  const desktop = {
    show: ({ key }: { key: string }) => void shown.push(key),
    withdraw: () => {},
    sounds: async () => false,
    quiet: async () => false,
    listen: () => () => {},
  } as unknown as Desktop
  const teller = startTelling(window, desktop)
  const rang: Lists = { p: [{ ...done("term"), task: false }] }
  say({ p: [stood("t1")] }, rang)
  word("t1")
  await vi.advanceTimersByTimeAsync(GATHER)
  await vi.waitFor(() => expect(shown).toEqual(["p:t1"]))

  // A machine that did not take the Person's Quiet says a word in it.
  quiet = true
  say({ p: [stood("t1"), stood("t2")] }, rang)
  word("t2")
  await vi.advanceTimersByTimeAsync(GATHER)
  expect(shown).toEqual(["p:t1"])
  teller.stop()
})
