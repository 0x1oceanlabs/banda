import { vi } from "vitest"
/** Where the Person's tab is, and whether it goes elsewhere now. */
const tab = vi.hoisted(() => ({ url: "https://example.com/a", goes: false }))
const told = vi.hoisted(() => ({
  /** Each step said of the tab's driver; none as its drive ended. */
  steps: [] as (string | undefined)[],
  /** How often Banda let go of the tab. */
  closed: 0,
  /** What each next look for a dialog finds. */
  dialogs: [] as unknown[],
  /** The tab's socket, once a test has a page to connect to. */
  socket: undefined as string | undefined,
}))
vi.mock("playwright-core", () => {
  const page = {
    on: () => {},
    off: () => {},
    isClosed: () => false,
    goto: () => Promise.reject(new Error("No site answers.")),
  }
  const connection = {
    on: () => {},
    off: () => {},
    contexts: () => [{ pages: () => [page] }],
    close: () => Promise.resolve(void told.closed++),
  }
  return { chromium: { connectOverCDP: () => Promise.resolve(connection) } }
})
vi.mock("electron", async () => {
  const { EventEmitter } = await import("node:events")
  const page = Object.assign(new EventEmitter(), {
    id: 7,
    isDestroyed: () => false,
    getType: () => "webview",
    getURL: () => tab.url,
    isWaitingForResponse: () => tab.goes,
  })
  return {
    ipcMain: new EventEmitter(),
    webContents: { fromId: (id: number) => (id === 7 ? page : null) },
  }
})
import { expect, it } from "@effect/vitest"
import type { Participant } from "@banda/contract"
import type { Dialog } from "@banda/contract/browser"
import { Look, type Refused } from "@banda/desktop-kit"
import { Effect, Layer, Stream } from "effect"
import { Cdp } from "./cdp"
import { Dialogs } from "./dialogs"
import { Drive } from "./drive"
import { Tabs } from "./tabs"

const agent: Participant = { kind: "agent", id: "agent-1" }
const person: Participant = { kind: "person", id: "person-1" }

/** The hands over a tab the Person lent, whose page none connects to: a
 * call that was let in says so, "There is no tab". */
const layer = Drive.layer.pipe(
  Layer.provide(
    Layer.mergeAll(
      Layer.succeed(Look)({
        current: Effect.succeed(null),
        changes: Stream.never,
      }),
      Layer.succeed(Cdp)({
        stop: () => Effect.void,
        drives: () => false,
        tab: () => told.socket,
      }),
      Layer.succeed(Dialogs)({
        changes: Stream.never,
        watch: () => ({ opened: new Promise(() => {}), stop: () => {} }),
        attached: () => {},
        current: () => (told.dialogs.shift() ?? null) as Dialog | null,
        revision: () => 0,
        answer: () => Effect.void,
        replay: () => {},
      }),
      Layer.succeed(Tabs)({
        all: () => [],
        changes: Stream.never,
        attached: () => {},
        seen: () => [],
        lend: () => Effect.void,
        lentTo: () => ({ agent: agent.id, thread: "t1", project: "p1" }),
        ended: () => {},
        hands: () => () => {},
        byHands: () => false,
        lends: Stream.never,
        create: () => Effect.never,
        created: () => Effect.void,
        tell: (news) => {
          if (news.kind === "driver") told.steps.push(news.driver?.step)
        },
      })
    )
  )
)

it.effect(
  "an Agent's call is done only at the host the engine checked, and never where it checked none",
  () =>
    Effect.gen(function* () {
      const drive = yield* Drive
      const calls = (by: Participant, checked?: string) => ({
        snapshot: drive.snapshot(7, by, checked),
        act: drive.act({ tab: 7, action: "click" }, by, checked),
        wait_for: drive.waitFor({ tab: 7, text: "Hi" }, by, checked),
        reload: drive.navigate({ tab: 7, to: "reload" }, by, checked),
      })
      /** Each call is refused with `code`, in words that have `says`. */
      const each = (
        by: Participant,
        checked: string | undefined,
        says: string
      ) =>
        Effect.forEach(Object.entries(calls(by, checked)), ([name, call]) =>
          Effect.map(
            Effect.flip(call as Effect.Effect<unknown, Refused>),
            (refused) => expect(refused.message, name).toContain(says)
          )
        )
      const letIn = "There is no tab 7"

      yield* each(agent, "example.com", letIn)
      yield* each(agent, "other.com", "went to another address")
      expect(yield* drive.where(7, agent)).toEqual({ url: tab.url })
      yield* each(agent, undefined, "did not check its site")
      yield* each(person, undefined, letIn)
      // To an address it goes from wherever it is.
      const goes = (checked?: string) =>
        Effect.flip(
          drive.navigate({ tab: 7, to: "https://a.com" }, agent, checked)
        )
      expect((yield* goes("a.com")).message).toContain(letIn)
      expect((yield* goes("example.com")).message).toContain("went to another")
      expect((yield* goes()).message).toContain("did not check its site")
      // To one the Person allowed since, only from where it was.
      const allowed = (from: string) =>
        Effect.flip(
          drive.navigate({ tab: 7, to: "https://a.com" }, agent, "a.com", from)
        )
      expect((yield* allowed(tab.url)).message).toContain(letIn)
      expect((yield* allowed(`${tab.url}#two`)).message).toContain(
        "went to another address while your Person was asked"
      )
      tab.goes = true
      expect((yield* allowed(tab.url)).message).toContain("while your Person")
      tab.goes = false

      // This computer's own page has no host to name, yet is checked too.
      tab.url = "http://localhost:5173/"
      yield* each(agent, "", letIn)
      yield* each(agent, undefined, "did not check its site")

      // Off the web an Agent only goes to an address.
      tab.url = "file:///home/person/notes.txt"
      const off = calls(agent, "")
      expect((yield* goes("a.com")).message).toContain(letIn)
      expect((yield* Effect.flip(off.snapshot)).message).toContain("shows none")
      expect((yield* Effect.flip(off.reload)).message).toContain("shows none")
    }).pipe(Effect.provide(layer))
)

it.effect(
  "an address the Person allowed since ends its drive as it loaded, as no turn's end does",
  () =>
    Effect.gen(function* () {
      tab.url = "https://example.com/a"
      told.socket = "ws://tab"
      const drive = yield* Drive
      const goes = (from?: string) =>
        Effect.map(
          Effect.flip(
            drive.navigate(
              { tab: 7, to: "https://a.com" },
              agent,
              "a.com",
              from
            )
          ),
          (refused) => expect(refused.message).toContain("No site answers")
        )
      yield* goes(tab.url)
      expect(told.steps).toEqual(["Going to a.com", undefined])
      expect(told.closed).toBe(1)
      // One the Agent goes to itself is its turn's to end.
      told.steps = []
      yield* goes()
      yield* goes(tab.url)
      expect(told.steps).toEqual(["Going to a.com"])
      expect(told.closed).toBe(1)
      yield* drive.settled(agent.id)
      expect(told.steps.at(-1)).toBeUndefined()
      expect(told.closed).toBe(2)
      // A page's dialog as it loads waits on Banda's hold.
      told.steps = []
      told.dialogs = [null, {}]
      yield* goes(tab.url)
      expect(told.steps).toEqual(["Going to a.com", undefined])
      expect(told.closed).toBe(2)
    }).pipe(
      Effect.provide(layer),
      Effect.ensuring(Effect.sync(() => (told.socket = undefined)))
    )
)
