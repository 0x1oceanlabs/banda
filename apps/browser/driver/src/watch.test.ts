import { EventEmitter } from "node:events"
import { setTimeout as sleep } from "node:timers/promises"
import type { CDPSession } from "playwright-core"
import { expect, test } from "vitest"
import type { Dialog } from "@banda/contract/browser"
import type { Heard } from "./dialogs"
import { layoutFor, watched, type Watching } from "./watch"

/** A dialog the page shows. */
const CONFIRM: Dialog = {
  id: "d1",
  kind: "confirm",
  message: "Leave?",
  url: "https://a.test/",
  default_prompt: "",
}

/** A tab's CDP session with no Chromium: what it was sent, and a frame
 * or a new title as the test says. */
function tab() {
  const events = new EventEmitter()
  const sent: [string, unknown][] = []
  let frames = 0
  let own = { targetId: "T", url: "https://a.test/", title: "A" }
  const session = {
    on: (name: string, heard: () => void) => events.on(name, heard),
    off: (name: string, heard: () => void) => events.off(name, heard),
    send: async (method: string, params?: unknown) => {
      sent.push([method, params])
      if (method === "Target.getTargetInfo") return { targetInfo: own }
      if (method === "Page.captureScreenshot") return { data: "sharp" }
      if (method === "Page.getNavigationHistory" && history.gone)
        throw new Error("Not attached to an active page")
      if (method === "Page.getNavigationHistory")
        return {
          currentIndex: history.at,
          entries: Array.from({ length: history.of }, (_, at) => ({
            url:
              history.blank && at === 0
                ? "about:blank"
                : `https://a.test/${at}`,
          })),
        }
      return {}
    },
  } as unknown as CDPSession
  /** The tab's history: how many pages, which it is on, whether the
   * first is the blank page it began on, and whether it has no page now,
   * as between two. */
  const history = { at: 0, of: 1, blank: false, gone: false }
  const told: [number, Watching][] = []
  let dialog: Dialog | null = null
  const hearing = new Set<(dialog: Dialog | null) => void>()
  const dialogs: Heard = {
    current: () => dialog,
    chooser: () => null,
    watch: () => ({ opened: new Promise(() => {}), stop: () => {} }),
    changed: (heard) => {
      hearing.add(heard)
      return () => hearing.delete(heard)
    },
  }
  return {
    session,
    dialogs,
    told,
    say: (watch: number, event: Watching) => void told.push([watch, event]),
    /** Chromium's next frame, of `data`: its own id for the ack. */
    frame: (data: string) => {
      events.emit("Page.screencastFrame", {
        data,
        sessionId: ++frames,
        metadata: { deviceWidth: 390, deviceHeight: 844 },
      })
      return frames
    },
    /** A new title, or address, as Chromium tells it. */
    titled: (targetId: string, title: string, url = "https://a.test/") => {
      const targetInfo = { targetId, url, title }
      if (targetId === own.targetId) own = targetInfo
      events.emit("Target.targetInfoChanged", { targetInfo })
    },
    history,
    /** The page opens a dialog, or it is answered. */
    asks: (open: boolean) => {
      dialog = open ? CONFIRM : null
      for (const heard of hearing) heard(dialog)
    },
    /** The methods it was sent, without those that only ask. */
    did: () =>
      sent
        .map(([method]) => method)
        .filter(
          (m) =>
            m !== "Target.getTargetInfo" && m !== "Page.getNavigationHistory"
        ),
    /** Chromium's frames that were acked, by their ids. */
    acked: () =>
      sent
        .filter(([method]) => method === "Page.screencastFrameAck")
        .map(([, params]) => (params as { sessionId: number }).sessionId),
    listeners: () => events.eventNames().length,
  }
}

/** Chromium is acked a frame's time after its last ack, at the soonest. */
const paced = () => sleep(120)

/** The frames `watch` was sent, by their numbers. */
const frames = (told: [number, Watching][], watch: number) =>
  told.flatMap(([to, event]) =>
    to === watch && event.kind === "frame" ? [event.frame] : []
  )

test("a watcher hears the page, who drives it and its picture at once, and the next frame only once it acked", async () => {
  const chromium = tab()
  const driver = { agent: "a1", step: "Reading the page" }
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => driver,
    chromium.say
  )
  expect(chromium.did()).toEqual([
    "Target.setDiscoverTargets",
    "Page.startScreencast",
  ])
  const first = chromium.frame("one")
  watch.add(7)
  expect(chromium.told).toEqual([
    [
      7,
      {
        kind: "page",
        url: "https://a.test/",
        title: "A",
        back: false,
        forward: false,
      },
    ],
    [7, { kind: "state", driver }],
    [7, { kind: "frame", frame: 1, data: "one", width: 390, height: 844 }],
  ])
  // Chromium is not acked before the watcher: it makes no frame more.
  expect(chromium.acked()).toEqual([])
  watch.ack(7, 1)
  expect(chromium.acked()).toEqual([first])
  // Two frames come while one is in flight: only the latest is sent.
  const second = chromium.frame("two")
  const third = chromium.frame("three")
  expect(frames(chromium.told, 7)).toEqual([1, 2])
  watch.ack(7, 2)
  await paced()
  expect(chromium.acked()).toEqual([first, second])
  expect(chromium.told.at(-1)![1]).toMatchObject({ frame: 3, data: "three" })
  // An ack of a frame it has not in flight counts for nothing.
  watch.ack(7, 2)
  watch.ack(8, 3)
  await paced()
  expect(chromium.acked()).toEqual([first, second])
  watch.ack(7, 3)
  await paced()
  expect(chromium.acked()).toEqual([first, second, third])
})

test("the fastest watcher paces Chromium, and a slow one misses frames", async () => {
  const chromium = tab()
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  watch.add(1)
  watch.add(2)
  chromium.frame("one")
  expect(frames(chromium.told, 1)).toEqual([1])
  expect(frames(chromium.told, 2)).toEqual([1])
  // The fast one acks each; the slow one none.
  watch.ack(1, 1)
  chromium.frame("two")
  watch.ack(1, 2)
  chromium.frame("three")
  watch.ack(1, 3)
  await paced()
  expect(chromium.acked()).toEqual([1, 2, 3])
  expect(frames(chromium.told, 1)).toEqual([1, 2, 3])
  expect(frames(chromium.told, 2)).toEqual([1])
  // Once it acks, it gets the latest, not those between.
  watch.ack(2, 1)
  expect(frames(chromium.told, 2)).toEqual([1, 3])
  // A new watcher gets the latest at once.
  watch.add(3)
  expect(frames(chromium.told, 3)).toEqual([3])
})

test("the screencast stops with the last watcher, and a watcher that goes holds Chromium up no more", async () => {
  const chromium = tab()
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  watch.add(1)
  watch.add(2)
  const first = chromium.frame("one")
  expect(watch.remove(1)).toBe(false)
  await paced()
  expect(chromium.acked()).toEqual([first])
  expect(chromium.did()).not.toContain("Page.stopScreencast")
  expect(watch.remove(2)).toBe(true)
  expect(chromium.did().slice(-2)).toEqual([
    "Page.stopScreencast",
    "Target.setDiscoverTargets",
  ])
  expect(chromium.listeners()).toBe(0)
})

test("a page's new title is told, another tab's is not, and a tab that closes ends its watches", async () => {
  const chromium = tab()
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  watch.add(1)
  chromium.told.length = 0
  chromium.titled("other", "Elsewhere")
  chromium.titled("T", "A")
  chromium.titled("T", "B")
  watch.drive({ agent: "a1", step: "Going back", at: { x: 3, y: 4 } })
  watch.end()
  expect(chromium.told).toEqual([
    [
      1,
      {
        kind: "page",
        url: "https://a.test/",
        title: "B",
        back: false,
        forward: false,
      },
    ],
    [
      1,
      {
        kind: "state",
        driver: { agent: "a1", step: "Going back", at: { x: 3, y: 4 } },
      },
    ],
    [1, { kind: "ended", why: "closed" }],
  ])
  expect(chromium.did()).toContain("Page.stopScreencast")
})

test("a still page is pictured once more, sharp, for a finer screen; the frame that picture repeats is no news", async () => {
  const chromium = tab()
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  watch.sharpen(2)
  watch.add(1)
  chromium.frame("one")
  watch.ack(1, 1)
  await sleep(350)
  expect(chromium.told.at(-1)![1]).toEqual({
    kind: "frame",
    frame: 2,
    data: "sharp",
    width: 390,
    height: 844,
  })
  // Taking it makes Chromium send the page without its scroll bars, then
  // as it was: neither is news, and the sharp picture stays.
  const bare = chromium.frame("bare")
  const again = chromium.frame("one")
  expect(chromium.acked()).toEqual([1, bare, again])
  watch.ack(1, 2)
  await sleep(350)
  expect(frames(chromium.told, 1)).toEqual([1, 2])
  // A frame that comes with the next picture and is not followed by the
  // one before was the page's own: it is taken, and pictured sharp.
  chromium.frame("moved")
  watch.ack(1, 3)
  await sleep(350)
  expect(chromium.told.at(-1)![1]).toMatchObject({ frame: 4, data: "sharp" })
  chromium.frame("moved on")
  watch.ack(1, 4)
  await sleep(300)
  expect(chromium.told.at(-1)![1]).toMatchObject({ frame: 5, data: "moved on" })
  watch.ack(1, 5)
  await sleep(600)
  expect(frames(chromium.told, 1)).toEqual([1, 2, 3, 4, 5, 6])
  // A page that shows a dialog is not pictured: that would wait for its
  // answer.
  chromium.asks(true)
  watch.ack(1, 6)
  chromium.frame("asks")
  await sleep(350)
  expect(frames(chromium.told, 1)).toEqual([1, 2, 3, 4, 5, 6, 7])
  // At the screen's own scale, the screencast's frames are sharp.
  watch.sharpen(1)
  chromium.asks(false)
  watch.ack(1, 7)
  chromium.frame("plain")
  await sleep(350)
  expect(frames(chromium.told, 1)).toEqual([1, 2, 3, 4, 5, 6, 7, 8])
})

test("a page is laid out no longer than a picture is, at a scale no finer than its sharp picture shows", () => {
  const pane = (width: number, height: number, scale: number) =>
    layoutFor({ width, height, scale, phone: false })
  expect(pane(1280, 800, 1)).toEqual({
    width: 1280,
    height: 800,
    scale: 1,
    phone: false,
  })
  // A phone at 3 is pictured 1920 long: at 2.27.
  const phone = layoutFor({ width: 390.4, height: 844, scale: 3, phone: true })
  expect(phone).toMatchObject({ width: 390, height: 844, phone: true })
  expect(phone.scale).toBeCloseTo(1920 / 844)
  expect(pane(1280, 800, 2).scale).toBe(1.5)
  // A longer Pane's page is laid out smaller, in its shape, and its
  // sharp picture has the Pane's own pixels.
  expect(pane(1920, 1080, 1)).toMatchObject({
    width: 1280,
    height: 720,
    scale: 1.5,
  })
  expect(pane(9000, 10, 0.5)).toMatchObject({ width: 1280, height: 200 })
  // It is never laid out coarser than its own pixels.
  expect(pane(600, 400, 0.5).scale).toBe(1)
})

test("a watcher hears where the tab's history goes from its page, as it goes there (#3479)", async () => {
  const chromium = tab()
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  watch.add(1)
  /** Where the last page news said the tab is. */
  const last = () => {
    const [, event] = chromium.told.findLast(([, e]) => e.kind === "page")!
    return event.kind === "page" && [event.url, event.back, event.forward]
  }
  expect(last()).toEqual(["https://a.test/", false, false])
  // A second page, then back to the first: the same address and title
  // as before, and only the history tells it apart.
  chromium.history.at = 1
  chromium.history.of = 2
  chromium.titled("T", "B", "https://b.test/")
  await sleep(0)
  expect(last()).toEqual(["https://b.test/", true, false])
  chromium.history.at = 0
  chromium.titled("T", "A")
  await sleep(0)
  expect(last()).toEqual(["https://a.test/", false, true])
  // A tab that kept the blank page it began on goes nowhere back to it
  // (#3502).
  chromium.history.blank = true
  chromium.history.at = 1
  chromium.titled("T", "B", "https://b.test/")
  await sleep(0)
  expect(last()).toEqual(["https://b.test/", false, false])
  watch.end()
})

test("where the tab's history goes is read again once the page landed, where it was read before that, or could not be (#3954)", async () => {
  const chromium = tab()
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  watch.add(1)
  const back = () => {
    const [, event] = chromium.told.findLast(([, e]) => e.kind === "page")!
    return event.kind === "page" && event.back
  }
  // Its address is said before the page is there: the history read then is
  // the last page's.
  chromium.titled("T", "B", "https://b.test/")
  await sleep(0)
  expect(back()).toBe(false)
  Object.assign(chromium.history, { at: 1, of: 2 })
  watch.landed()
  await sleep(0)
  expect(back()).toBe(true)

  // Between two pages there is none to read: it is as the tab is looked at
  // next, if by then it landed unheard.
  Object.assign(chromium.history, { at: 0, gone: true })
  chromium.titled("T", "A")
  await sleep(0)
  expect(back()).toBe(true)
  chromium.history.gone = false
  chromium.titled("T", "A again")
  await sleep(0)
  expect(back()).toBe(false)
  watch.end()
})

test("a page that landed while a watch of it started has its history read again (#3954)", async () => {
  const chromium = tab()
  const { session, history } = chromium
  const send = session.send.bind(session) as (
    method: string,
    params?: unknown
  ) => Promise<unknown>
  // It lands after the first reading, with no one to say so to yet.
  session.send = ((method: string, params?: unknown) => {
    if (method === "Page.startScreencast")
      Object.assign(history, { at: 1, of: 2 })
    return send(method, params)
  }) as typeof session.send
  const watch = await watched(
    session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  watch.add(1)
  await sleep(0)
  const [, event] = chromium.told.findLast(([, e]) => e.kind === "page")!
  expect(event).toMatchObject({ back: true, forward: false })
  watch.end()
})

test("a watcher hears the page's dialog with who drives, at once, as it opens and as it is answered, until it ends (#3502)", async () => {
  const chromium = tab()
  const watch = await watched(
    chromium.session,
    chromium.dialogs,
    () => null,
    chromium.say
  )
  /** The dialog each state `to` heard says, none as null. */
  const dialogs = (to: number) =>
    chromium.told.flatMap(([at, event]) =>
      at === to && event.kind === "state" ? [event.dialog ?? null] : []
    )
  watch.add(1)
  chromium.asks(true)
  // One who comes while it shows hears it at once.
  watch.add(2)
  chromium.asks(false)
  expect(dialogs(1)).toEqual([null, CONFIRM, null])
  expect(dialogs(2)).toEqual([CONFIRM, null])
  // A watch that ended hears no more.
  watch.end()
  chromium.asks(true)
  expect(dialogs(1)).toEqual([null, CONFIRM, null])
})
