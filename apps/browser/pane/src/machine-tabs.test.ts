import type { Engine, ProjectId, Refusal } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import { expect, test } from "vitest"
import { followMachineTabs, lentAsk, readMachineTabs } from "./machine-tabs"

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
  // Of two on one tab, the newer, which comes last.
  const newer = {
    ...asking,
    asks: "github.com",
    question: { thread: "t1", ask: "q2" },
  }
  arc.streams[0]!.say([asking, newer])
  expect(lentAsk(project, 7)).toEqual(newer)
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
