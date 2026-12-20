import type { Engine, ProjectId, Refusal } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import { expect, test, vi } from "vitest"
import {
  followMachineTabs,
  iconed,
  lentAsk,
  readMachineTabs,
} from "./machine-tabs"

const tab = (id: number, more: Partial<SeenTab> = {}): SeenTab => ({
  id,
  url: "https://a.test/",
  title: "A",
  driven: false,
  lent: false,
  place: "machine",
  ...more,
})

/** A machine as the store asks it: the streams it has open, each to say
 * a list on or to end, and what `browser.tabs` answers, counted. */
function machine(lists: () => SeenTab[] = () => []) {
  const streams: {
    project: ProjectId | undefined
    say: (tabs: SeenTab[]) => void
    end: (refusal?: Refusal) => void
    stopped: boolean
  }[] = []
  const made = { streams, reads: 0, engine: {} as Engine }
  made.engine = {
    stream: (
      project: ProjectId | undefined,
      method: string,
      _: unknown,
      say: (tabs: SeenTab[]) => void,
      end: (refusal?: Refusal) => void
    ) => {
      expect(method).toBe("browser.following")
      const stream = { project, say, end, stopped: false }
      streams.push(stream)
      return () => {
        stream.stopped = true
      }
    },
    call: (method: string) => {
      expect(method).toBe("browser.tabs")
      made.reads += 1
      return Promise.resolve(lists())
    },
  } as unknown as Engine
  return made
}

/** Lets what was put off until the turn's end run. */
const settled = () => new Promise((done) => setTimeout(done))
const ids = (tabs: readonly SeenTab[]) => tabs.map((each) => each.id)

test("a Project's machine tabs come on one stream while anything follows them, each list whole, and nothing is read meanwhile", async () => {
  const project = "followed" as ProjectId
  const arc = machine(() => [tab(9)])
  const first = followMachineTabs(arc.engine, project)
  const second = followMachineTabs(arc.engine, project)
  expect(arc.streams).toHaveLength(1)
  expect(arc.streams[0]!.project).toBe(project)

  // Only a machine's tabs are kept, as its list says them.
  arc.streams[0]!.say([
    tab(1, { driving: { agent: "a1", step: "Reading the page" } }),
    tab(2, { place: "window" }),
  ])
  expect(await readMachineTabs(arc.engine, project)).toEqual([
    tab(1, { driving: { agent: "a1", step: "Reading the page" } }),
  ])
  // A tab that closed is gone with the next list: nothing asks for it.
  arc.streams[0]!.say([])
  expect(await readMachineTabs(arc.engine, project)).toEqual([])
  expect(arc.reads).toBe(0)

  // The stream ends with its last follower, not before.
  first()
  await settled()
  expect(arc.streams[0]!.stopped).toBe(false)
  second()
  second()
  await settled()
  expect(arc.streams[0]!.stopped).toBe(true)
  // Followed again, it is asked for again.
  const again = followMachineTabs(arc.engine, project)
  expect(arc.streams).toHaveLength(2)
  again()
  await settled()
})

test("one Task shown in place of another keeps the Project's stream", async () => {
  const project = "kept" as ProjectId
  const arc = machine()
  const one = followMachineTabs(arc.engine, project)
  one()
  const other = followMachineTabs(arc.engine, project)
  await settled()
  expect(arc.streams).toHaveLength(1)
  expect(arc.streams[0]!.stopped).toBe(false)
  other()
  await settled()
})

test("a machine with no such stream, as an older build, is read as before: when something follows, and when something asks", async () => {
  const project = "older" as ProjectId
  let there = [tab(1)]
  const old = machine(() => there)
  const stop = followMachineTabs(old.engine, project)
  old.streams[0]!.end({ code: "not_found", message: "No such method." })
  await settled()
  expect(old.reads).toBe(1)
  expect(ids(await readMachineTabs(old.engine, project))).toEqual([1])
  // A tab opened, or a watch ended: read again.
  there = [tab(1), tab(2), tab(3, { place: "window" })]
  expect(ids(await readMachineTabs(old.engine, project))).toEqual([1, 2])
  // Another follower reads again, and asks for no stream it refused.
  const reads = old.reads
  const more = followMachineTabs(old.engine, project)
  await settled()
  expect(old.streams).toHaveLength(1)
  expect(old.reads).toBe(reads + 1)
  stop()
  more()
  await settled()
})

test("a list read before the stream said one is not kept over the stream's", async () => {
  const project = "raced" as ProjectId
  const arc = machine(() => [tab(7)])
  const stop = followMachineTabs(arc.engine, project)
  // Asked before the stream's first list, as by a Pane just drawn.
  const read = readMachineTabs(arc.engine, project)
  arc.streams[0]!.say([tab(1)])
  expect(ids(await read)).toEqual([1])
  expect(ids(await readMachineTabs(arc.engine, project))).toEqual([1])
  stop()
  await settled()
})

test("a machine that refuses the read too, as one from before it had any tabs, has none", async () => {
  const project = "none" as ProjectId
  const old = machine()
  old.engine.call = (() =>
    Promise.reject(new Error("no such method"))) as unknown as Engine["call"]
  const stop = followMachineTabs(old.engine, project)
  old.streams[0]!.end()
  expect(await readMachineTabs(old.engine, project)).toEqual([])
  stop()
  await settled()
})

test("a machine that refuses the stream and the read, as one with no browser part, is not read again for a Task shown within REASK; after it, or followed anew, it is (#4710)", async () => {
  vi.useFakeTimers({ toFake: ["Date"] })
  try {
    const project = "partless" as ProjectId
    const bare = machine()
    let reads = 0
    bare.engine.call = (() => {
      reads += 1
      return Promise.reject(new Error("browser does not run in that Project."))
    }) as unknown as Engine["call"]
    const first = followMachineTabs(bare.engine, project)
    bare.streams[0]!.end({
      code: "app_unavailable",
      message: "browser does not run in that Project.",
    })
    await settled()
    expect(reads).toBe(1)
    // More Tasks of the Project shown: no read.
    const second = followMachineTabs(bare.engine, project)
    vi.advanceTimersByTime(29_000)
    const third = followMachineTabs(bare.engine, project)
    await settled()
    expect(reads).toBe(1)
    // Later, it may answer: one read.
    vi.advanceTimersByTime(2_000)
    const fourth = followMachineTabs(bare.engine, project)
    await settled()
    expect(reads).toBe(2)
    expect(bare.streams).toHaveLength(1)
    for (const stop of [first, second, third, fourth]) stop()
    await settled()
    // Followed anew: a new stream, and once it is refused one read.
    const again = followMachineTabs(bare.engine, project)
    expect(bare.streams).toHaveLength(2)
    bare.streams[1]!.end()
    await settled()
    expect(reads).toBe(3)
    again()
    await settled()
  } finally {
    vi.useRealTimers()
  }
})

test("a tab lent from the window shows the Question its Agent's Task asks, until it is answered or the stream ends", async () => {
  const project = "lent" as ProjectId
  const arc = machine()
  const stop = followMachineTabs(arc.engine, project)
  const asking = tab(7, {
    url: "",
    title: "",
    lent: true,
    place: "window",
    driving: { agent: "a1", step: "" },
    asks: "gitlab.com",
    question: { thread: "t1", ask: "q1" },
  })
  arc.streams[0]!.say([tab(1), asking, tab(8, { place: "window" })])
  // The lent tab's page, by its web contents' ID, has its Question; the
  // machine's list is the machine's tabs alone.
  expect(lentAsk(project, 7)).toEqual(asking)
  expect(lentAsk(project, 8)).toBeUndefined()
  expect(lentAsk(project, null)).toBeUndefined()
  expect(ids(await readMachineTabs(arc.engine, project))).toEqual([1])
  // Answered, here or in the Task, it asks no more.
  arc.streams[0]!.say([tab(1)])
  expect(lentAsk(project, 7)).toBeUndefined()
  // A stream that ends leaves no Question standing.
  arc.streams[0]!.say([asking])
  arc.streams[0]!.end()
  expect(lentAsk(project, 7)).toBeUndefined()
  stop()
  await settled()
})

test("a stream that says each icon once has its tabs keep the icon said before by its key; a machine that names no key says each as it is (#4349)", () => {
  const icons = new Map<string, string>()
  const png = "data:image/png;base64,aWNvbg=="
  const first = iconed([tab(1, { icon: png, icon_key: "k1" })], icons)
  expect(first[0]!.icon).toBe(png)
  const later = iconed(
    [tab(1, { icon_key: "k1" }), tab(2, { icon_key: "k1" }), tab(3)],
    icons
  )
  expect(later.map((each) => each.icon)).toEqual([png, png, undefined])
  // A key no tab names is forgotten, as the engine forgets it.
  iconed([tab(3)], icons)
  expect(icons.size).toBe(0)
  // An older machine's tab, with its icon and no key.
  expect(iconed([tab(4, { icon: png })], new Map())[0]!.icon).toBe(png)
})

test("the stream is asked to say each icon once, and a new stream's icons are its own (#4349)", async () => {
  const project = "iconed" as ProjectId
  const asked: unknown[] = []
  const arc = machine()
  const stream = arc.engine.stream.bind(arc.engine)
  arc.engine.stream = ((...args: Parameters<Engine["stream"]>) => {
    asked.push(args[2])
    return stream(...args)
  }) as Engine["stream"]
  const stop = followMachineTabs(arc.engine, project)
  expect(asked).toEqual([{ once: true }])
  const png = "data:image/png;base64,aWNvbg=="
  arc.streams[0]!.say([tab(1, { icon: png, icon_key: "k1" })])
  arc.streams[0]!.say([tab(1, { icon_key: "k1", title: "B" })])
  await expect(readMachineTabs(arc.engine, project)).resolves.toMatchObject([
    { icon: png, title: "B" },
  ])
  stop()
})
