import { vi } from "vitest"
/** The pages Electron knows, by their IDs. */
const known = vi.hoisted(() => new Map<number, unknown>())
vi.mock("electron", () => ({
  webContents: { fromId: (id: number) => known.get(id) },
}))
import { EventEmitter } from "node:events"
import { expect, it } from "@effect/vitest"
import type { Participant } from "@banda/contract"
import { Window } from "@banda/desktop-kit"
import { Effect, Fiber, Layer, Stream } from "effect"
import type { BrowserWindow, WebContents } from "electron"
import { type LendChange, Tabs } from "./tabs"

const work = "0199a3c4-0000-7000-8000-000000000001"
const other = "0199a3c4-0000-7000-8000-000000000002"
const agent: Participant = { kind: "agent", id: "agent-1" }
const person: Participant = { kind: "person", id: "person-1" }

/** A window's page, which keeps what main tells it in `told`. */
const windowPage = (told: unknown[]) => ({
  isDestroyed: () => false,
  send: (_: string, news: unknown) => told.push(news),
})

/** A tab's page, until it is destroyed, in a window that keeps what main
 * tells it in `told`. */
function pageOf(id: number, told: unknown[] = []) {
  let gone = false
  const page = Object.assign(new EventEmitter(), {
    id,
    isDestroyed: () => gone,
    getType: () => "webview",
    getTitle: () => `Tab ${id}`,
    hostWebContents: windowPage(told),
  }) as unknown as WebContents
  page.once("destroyed", () => (gone = true))
  known.set(id, page)
  return page
}

/** Each lend that begins or ends, as `count` of them come. */
const lendsOf = (tabs: Tabs["Service"], count: number) =>
  Effect.gen(function* () {
    const heard = yield* Effect.forkChild(
      tabs.lends.pipe(Stream.take(count), Stream.runCollect)
    )
    // It hears from when it runs.
    yield* Effect.yieldNow
    return Effect.map(Fiber.join(heard), (changes) =>
      changes.map(({ page, lend, lending, title }: LendChange) => [
        page.id,
        lend.agent,
        lending,
        title,
      ])
    )
  })

/** Tabs over Banda's window, whose page keeps what it is told in `told`. */
function tabsTelling(told: unknown[]) {
  const shown = {
    webContents: windowPage(told),
  } as unknown as BrowserWindow
  return Tabs.layer.pipe(Layer.provide(Window.layer(() => shown)))
}

it.effect("a tab no one lent is in no call's reach", () =>
  Effect.gen(function* () {
    const tabs = yield* Tabs
    const mine = pageOf(1)
    tabs.attached(mine)
    expect(tabs.all()).toEqual([mine])
    expect(tabs.seen(work, agent)).toEqual([])
    expect(tabs.seen(work, person)).toEqual([])
  }).pipe(Effect.provide(tabsTelling([])))
)

it.effect("a tab asked for is the page a Pane made for it, or refused", () => {
  const told: { kind: string; request: string; url?: string }[] = []
  return Effect.gen(function* () {
    const tabs = yield* Tabs
    const mine = pageOf(11)
    const stray = pageOf(12)
    tabs.attached(mine)

    /** Asks for a tab, and the window makes `page` for it. */
    const made = (page: WebContents) =>
      Effect.gen(function* () {
        const asking = yield* Effect.forkChild(
          tabs.create({ url: "https://a.test/" })
        )
        yield* Effect.yieldNow
        const asked = told.at(-1)!
        expect(asked).toMatchObject({ kind: "create", url: "https://a.test/" })
        yield* tabs.created(asked.request, page.id)
        return yield* Fiber.join(asking).pipe(Effect.result)
      })

    const theirs = yield* made(mine)
    expect(theirs._tag === "Success" && theirs.success).toBe(mine)
    // A page that attached as no tab of the browser's is none.
    expect((yield* made(stray))._tag).toBe("Failure")
  }).pipe(Effect.provide(tabsTelling(told)))
})

it.effect(
  "news of a tab goes to the window that holds its page (#4887)",
  () => {
    const told: unknown[] = []
    const own: unknown[] = []
    return Effect.gen(function* () {
      const tabs = yield* Tabs
      const out = pageOf(15, own)
      tabs.tell({ kind: "close", from: out.id })
      expect([told, own.splice(0)]).toEqual([
        [],
        [{ kind: "close", from: out.id }],
      ])
      // One whose window goes, or that is gone, is in none.
      const holder = out.hostWebContents!
      holder.isDestroyed = () => true
      tabs.tell({ kind: "close", from: out.id })
      holder.isDestroyed = () => false
      ;(out as unknown as EventEmitter).emit("destroyed")
      tabs.tell({ kind: "close", from: out.id })
      expect([told, own]).toEqual([[], []])
    }).pipe(Effect.provide(tabsTelling(told)))
  }
)

it.effect(
  "a tab is asked for in the window of the page it comes from, and in Banda's once that is gone (#4889)",
  () => {
    const told: unknown[] = []
    const own: unknown[] = []
    return Effect.gen(function* () {
      const tabs = yield* Tabs
      const by = pageOf(17, own)
      yield* Effect.forkChild(tabs.create({ by }))
      yield* Effect.yieldNow
      expect([told, own.splice(0)]).toMatchObject([[], [{ kind: "create" }]])
      by.hostWebContents!.isDestroyed = () => true
      yield* Effect.forkChild(tabs.create({ by }))
      yield* Effect.yieldNow
      expect([told, own]).toMatchObject([[{ kind: "create" }], []])
    }).pipe(Effect.provide(tabsTelling(told)))
  }
)

const lendTo = (id: string, project = work) => ({
  agent: id,
  thread: `thread of ${id}`,
  project,
})

it.effect(
  "a tab the Person lends one Task is in its Agent's reach alone, until they take it back",
  () => {
    const told: unknown[] = []
    return Effect.gen(function* () {
      const tabs = yield* Tabs
      const mine = pageOf(20, told)
      const loose = pageOf(22)
      tabs.attached(mine)
      const heard = yield* lendsOf(tabs, 4)

      yield* tabs.lend(mine.id, lendTo("agent-1"))
      expect(tabs.lentTo(mine)?.agent).toBe("agent-1")
      expect(tabs.seen(work, agent)).toEqual([mine])
      // No other Agent, no Person's call, and no call of its Agent from
      // another Project reaches it.
      expect(tabs.seen(work, { kind: "agent", id: "agent-2" })).toEqual([])
      expect(tabs.seen(work, person)).toEqual([])
      expect(tabs.seen(other, agent)).toEqual([])
      expect(told.at(-1)).toEqual({
        kind: "lent",
        from: 20,
        lend: lendTo("agent-1"),
      })

      // Only a tab is lent: not a page no Pane holds, nor one there is
      // not.
      for (const id of [loose.id, 99]) {
        const refused = yield* Effect.result(tabs.lend(id, lendTo("agent-1")))
        expect(refused._tag === "Failure" && refused.failure.message).toBe(
          "Only a tab of yours is lent."
        )
      }

      // Lent to another Thread, it is the first's no more.
      yield* tabs.lend(mine.id, lendTo("agent-2"))
      expect(tabs.seen(work, agent)).toEqual([])
      expect(tabs.seen(work, { kind: "agent", id: "agent-2" })).toEqual([mine])
      // Taken back, it is no Thread's.
      yield* tabs.lend(mine.id, null)
      expect(tabs.lentTo(mine)).toBeUndefined()
      expect(tabs.seen(work, { kind: "agent", id: "agent-2" })).toEqual([])
      expect(told.at(-1)).toEqual({ kind: "lent", from: 20, lend: null })
      // Taken back again, nothing more happens.
      yield* tabs.lend(mine.id, null)

      expect(yield* heard).toEqual([
        [20, "agent-1", "lent", "Tab 20"],
        [20, "agent-1", "back", "Tab 20"],
        [20, "agent-2", "lent", "Tab 20"],
        [20, "agent-2", "back", "Tab 20"],
      ])
    }).pipe(Effect.provide(tabsTelling(told)))
  }
)

it.effect(
  "a lend ends as its tab closes, as its Task's session ends, and as every session does",
  () =>
    Effect.gen(function* () {
      const tabs = yield* Tabs
      const [closing, kept, other, last] = [30, 31, 32, 33].map((id) =>
        pageOf(id)
      )
      for (const page of [closing, kept, other, last]) tabs.attached(page)
      const heard = yield* lendsOf(tabs, 8)

      yield* tabs.lend(closing.id, lendTo("agent-1"))
      ;(closing as unknown as EventEmitter).emit("destroyed")
      expect(tabs.seen(work, agent)).toEqual([])

      // The session of one Thread ends: its lends alone end.
      yield* tabs.lend(kept.id, lendTo("agent-1"))
      yield* tabs.lend(other.id, lendTo("agent-2"))
      tabs.ended("agent-1")
      expect(tabs.lentTo(kept)).toBeUndefined()
      expect(tabs.lentTo(other)?.agent).toBe("agent-2")

      // Every session ends: every lend does.
      yield* tabs.lend(last.id, lendTo("agent-1"))
      tabs.ended()
      expect(tabs.lentTo(other)).toBeUndefined()
      expect(tabs.lentTo(last)).toBeUndefined()

      expect(yield* heard).toEqual([
        [30, "agent-1", "lent", "Tab 30"],
        // A tab that went has no title to say.
        [30, "agent-1", "closed", ""],
        [31, "agent-1", "lent", "Tab 31"],
        [32, "agent-2", "lent", "Tab 32"],
        [31, "agent-1", "session", "Tab 31"],
        [33, "agent-1", "lent", "Tab 33"],
        [32, "agent-2", "session", "Tab 32"],
        [33, "agent-1", "session", "Tab 33"],
      ])
    }).pipe(Effect.provide(tabsTelling([])))
)

it.effect(
  "what a tab hears while Banda's hands act in it is theirs, until each act is done",
  () =>
    Effect.gen(function* () {
      const tabs = yield* Tabs
      expect(tabs.byHands(40)).toBe(false)
      const one = tabs.hands(40)
      const two = tabs.hands(40)
      expect(tabs.byHands(40)).toBe(true)
      expect(tabs.byHands(41)).toBe(false)
      one()
      // Done twice, an act ends once.
      one()
      expect(tabs.byHands(40)).toBe(true)
      two()
      expect(tabs.byHands(40)).toBe(false)
    }).pipe(Effect.provide(tabsTelling([])))
)
