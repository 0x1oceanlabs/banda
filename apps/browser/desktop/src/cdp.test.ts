import { randomBytes } from "node:crypto"
import { once } from "node:events"
import { request } from "node:http"
import type { Socket } from "node:net"
import { vi } from "vitest"
vi.mock("electron", async () => {
  const { EventEmitter } = await import("node:events")
  return { ipcMain: new EventEmitter() }
})
import { expect, it } from "@effect/vitest"
import { Effect, Layer, Stream } from "effect"
import { TestClock } from "effect/testing"
import type { WebContents } from "electron"
import { Dialogs } from "./dialogs"
import { Cdp } from "./cdp"
import { Window } from "@banda/desktop-kit"
import { Tabs } from "./tabs"

type Listener = (...args: unknown[]) => void
/** What the desktop tells the browser's Panes. */
type BrowserNews = Parameters<Tabs["Service"]["tell"]>[0]

/**
 * A tab whose debugger answers as Chromium's does, in short: its target
 * ID, a session of its own for each `Target.attachToTarget`, and
 * `Runtime.evaluate` with the session it came in.
 */
function fakeTab(id: number) {
  const listeners = new Map<string, Set<Listener>>()
  /** Whether it may slow down while hidden, as it was last set. */
  const throttled: boolean[] = []
  /** How it was reloaded, each time. */
  const reloaded: string[] = []
  const captured: number[] = []
  const sessions = new Set<string>()
  let destroyed = false
  let attached = false
  let made = 0
  const emit = (event: string, ...args: unknown[]) =>
    listeners.get(event)?.forEach((listener) => listener({}, ...args))
  const debuggee = {
    attach: () => {
      if (attached) throw new Error("Debugger is already attached")
      attached = true
    },
    detach: () => {
      attached = false
    },
    isAttached: () => attached,
    on: (event: string, listener: Listener) => {
      const set = listeners.get(event) ?? new Set()
      set.add(listener)
      listeners.set(event, set)
      return debuggee
    },
    removeListener: (event: string, listener: Listener) => {
      listeners.get(event)?.delete(listener)
      return debuggee
    },
    sendCommand: async (
      method: string,
      params: Record<string, unknown> = {},
      sessionId?: string
    ) => {
      if (!attached) throw new Error("Debugger is not attached")
      if (method === "Target.getTargetInfo")
        return { targetInfo: { targetId: `T${id}` } }
      if (method === "Target.attachToTarget") {
        const session = `S${id}.${++made}`
        sessions.add(session)
        return { sessionId: session }
      }
      if (method === "Target.detachFromTarget") {
        sessions.delete(String(params.sessionId))
        return {}
      }
      if (method === "Page.captureScreenshot")
        return { data: Buffer.from("chromium capture").toString("base64") }
      if (method === "Runtime.evaluate" && sessionId && sessions.has(sessionId))
        return { result: { value: `${params.expression} in ${sessionId}` } }
      throw new Error(`'${method}' wasn't found`)
    },
  }
  const page = {
    id,
    getURL: () => `https://example.com/${id}`,
    getTitle: () => `Tab ${id}`,
    executeJavaScriptInIsolatedWorld: async () => undefined,
    capturePage: async () => {
      captured.push(id)
      return { toPNG: () => Buffer.from("native viewport") }
    },
    isDestroyed: () => destroyed,
    setBackgroundThrottling: (allowed: boolean) => throttled.push(allowed),
    reload: () => reloaded.push("reload"),
    reloadIgnoringCache: () => reloaded.push("ignoring cache"),
    debugger: debuggee,
  }
  return {
    page: page as unknown as WebContents,
    sessions,
    emit,
    debuggee,
    throttled,
    reloaded,
    captured,
    /** Its page goes, as a closed tab's does. */
    close: () => {
      destroyed = true
    },
  }
}

/** The tabs' sockets over `pages`; what they tell the Panes goes to
 * `told`. */
function socketsOver(pages: WebContents[], told: BrowserNews[] = []) {
  const tabs = Layer.succeed(Tabs)({
    all: () => pages,
    changes: Stream.never,
    attached: () => {},
    seen: () => pages,
    lend: () => Effect.void,
    lentTo: () => undefined,
    ended: () => {},
    hands: () => () => {},
    byHands: () => false,
    lends: Stream.never,
    create: () => Effect.never,
    created: () => Effect.void,
    tell: (news) => void told.push(news),
  })
  return Cdp.layer(() => "Banda's browser").pipe(
    Layer.provide(
      Layer.mergeAll(
        Dialogs.layer.pipe(Layer.provideMerge(tabs)),
        Window.layer(() => null)
      )
    )
  )
}

/** A CDP client on `url`: what it sends, and what it hears. */
async function connect(url: string) {
  const socket = new WebSocket(url)
  const heard: Record<string, unknown>[] = []
  const waiting = new Set<() => void>()
  socket.addEventListener("message", (event) => {
    heard.push(JSON.parse(String(event.data)))
    for (const wake of waiting) wake()
  })
  await new Promise((open, fail) => {
    socket.addEventListener("open", open)
    socket.addEventListener("error", fail)
  })
  let id = 0
  /** The first message `match` takes, waiting for it. */
  const hear = (match: (message: Record<string, unknown>) => boolean) =>
    new Promise<Record<string, unknown>>((done) => {
      const look = () => {
        const found = heard.find(match)
        if (!found) return
        waiting.delete(look)
        done(found)
      }
      waiting.add(look)
      look()
    })
  return {
    socket,
    hear,
    send: (method: string, params = {}, sessionId?: string) => {
      const sent = ++id
      socket.send(JSON.stringify({ id: sent, method, params, sessionId }))
      return hear((message) => message.id === sent)
    },
  }
}

/** The first frame of what a server sent and what is left, or how many
 * bytes it takes while it is not whole. A server's frames are not masked,
 * nor split by `ws`. */
function frameOf(
  buffer: Buffer
): { text?: string; rest: Buffer } | { wanted: number } {
  if (buffer.length < 2) return { wanted: 2 }
  const short = buffer[1]! & 0x7f
  const start = short === 126 ? 4 : short === 127 ? 10 : 2
  if (buffer.length < start) return { wanted: start }
  const length =
    short === 126
      ? buffer.readUInt16BE(2)
      : short === 127
        ? Number(buffer.readBigUInt64BE(2))
        : short
  const end = start + length
  if (buffer.length < end) return { wanted: end }
  const text =
    (buffer[0]! & 0x0f) === 1 ? buffer.toString("utf8", start, end) : undefined
  return { text, rest: buffer.subarray(end) }
}

/** A CDP client on `url` over a bare socket, as `connect`'s but one that
 * stops reading while `pause`d: a client that stalls. What it heard keeps
 * no `data`, which would hold the test's memory. */
async function stalling(url: string) {
  const asked = request(url.replace(/^ws:/, "http:"), {
    headers: {
      Upgrade: "websocket",
      Connection: "Upgrade",
      "Sec-WebSocket-Key": randomBytes(16).toString("base64"),
      "Sec-WebSocket-Version": "13",
    },
  })
  asked.end()
  const [, tcp, head] = (await once(asked, "upgrade")) as [
    unknown,
    Socket,
    Buffer,
  ]
  const heard: Record<string, unknown>[] = []
  let closed = false
  /** What came and is not read yet, joined only once the next frame is
   * whole: joined at each chunk, a frame of many MB takes seconds. */
  let chunks: Buffer[] = []
  let size = 0
  let wanted = 0
  const read = (chunk: Buffer) => {
    chunks.push(chunk)
    size += chunk.length
    if (size < wanted) return
    let buffer = chunks.length === 1 ? chunk : Buffer.concat(chunks)
    let frame = frameOf(buffer)
    while ("rest" in frame) {
      if (frame.text !== undefined) {
        const message = JSON.parse(frame.text) as {
          params?: { data?: unknown }
        }
        delete message.params?.data
        heard.push(message)
      }
      buffer = frame.rest
      frame = frameOf(buffer)
    }
    wanted = frame.wanted
    chunks = [buffer]
    size = buffer.length
  }
  if (head.length > 0) read(head)
  tcp.on("data", read)
  tcp.on("close", () => (closed = true))
  let id = 0
  return {
    heard,
    closed: () => closed,
    pause: () => tcp.pause(),
    resume: () => tcp.resume(),
    /** Sends a command, in a frame masked with zeros as a client's must
     * be, and waits for its answer. */
    send: async (method: string, params = {}) => {
      const sent = ++id
      const body = Buffer.from(JSON.stringify({ id: sent, method, params }))
      const length =
        body.length < 126
          ? [0x80 | body.length]
          : [0x80 | 126, body.length >> 8, body.length & 0xff]
      tcp.write(
        Buffer.concat([Buffer.from([0x81, ...length]), Buffer.alloc(4), body])
      )
      const answered = (message: Record<string, unknown>) => message.id === sent
      await Effect.runPromise(until(() => heard.some(answered)))
      return heard.find(answered)!
    },
    end: () => tcp.destroy(),
  }
}

/** A frame of a screencast, some hundred kB as Chromium's are. */
const FRAME = "x".repeat(200_000)
/** The numbers of the frames `client` heard, in turn. */
const framesOf = (client: { heard: Record<string, unknown>[] }) =>
  client.heard
    .filter((each) => each.method === "Page.screencastFrame")
    .map((each) => (each.params as { n: number }).n)

/** Whether a client can open a socket at `url`. */
const opens = (url: string) =>
  Effect.promise(() =>
    connect(url).then(
      ({ socket }) => {
        socket.close()
        return true
      },
      () => false
    )
  )

/** Waits until `done` is so. */
const until = (done: () => boolean) =>
  Effect.promise(async () => {
    while (!done()) await new Promise((wake) => setTimeout(wake, 10))
  })

/** A session of `client` on the tab of `targetId`. */
const sessionOn = (
  client: {
    send: (method: string, params?: object) => Promise<Record<string, unknown>>
  },
  targetId: string
) =>
  Effect.promise(async () => {
    const answer = await client.send("Target.attachToTarget", {
      targetId,
      flatten: true,
    })
    return (answer.result as { sessionId: string }).sessionId
  })

it.live(
  "a tab's socket opens once and sees its tab alone; leaving detaches it",
  () => {
    const one = fakeTab(1)
    const two = fakeTab(2)
    return Effect.gen(function* () {
      const cdp = yield* Cdp
      const address = cdp.tab(1)!
      expect(address).toMatch(
        /^ws:\/\/127\.0\.0\.1:\d+\/devtools\/tab\/[0-9a-f]{48}$/
      )
      // Each socket handed out has an address of its own.
      expect(cdp.tab(1)).not.toBe(address)
      // A tab there is not has none.
      expect(cdp.tab(3)).toBeUndefined()
      const [first, second] = yield* Effect.promise(() =>
        Promise.all([connect(address), connect(cdp.tab(1)!)])
      )
      // An address opens once.
      expect(yield* opens(address)).toBe(false)

      // Its one target is its tab.
      const targets = yield* Effect.promise(() =>
        first.send("Target.getTargets")
      )
      expect(targets.result).toEqual({
        targetInfos: [
          {
            targetId: "T1",
            type: "page",
            title: "Tab 1",
            url: "https://example.com/1",
            attached: false,
            canAccessOpener: false,
            browserContextId: "banda",
          },
        ],
      })
      // Another tab, known by its target, is not there to it.
      yield* Effect.promise(async () => {
        const two = await connect(cdp.tab(2)!)
        await two.send("Target.getTargets")
        two.socket.close()
      })
      const other = yield* Effect.promise(() =>
        first.send("Target.attachToTarget", { targetId: "T2", flatten: true })
      )
      expect(other.error).toEqual({
        code: -32000,
        message: "No target with given id found",
      })
      expect(two.sessions.size).toBe(0)

      // Two clients on the tab have a session each.
      const mine = yield* sessionOn(first, "T1")
      const theirs = yield* sessionOn(second, "T1")
      expect(mine).not.toBe(theirs)
      expect(one.sessions).toEqual(new Set([mine, theirs]))
      const answer = yield* Effect.promise(() =>
        first.send("Runtime.evaluate", { expression: "1 + 1" }, mine)
      )
      expect(answer.result).toEqual({ result: { value: `1 + 1 in ${mine}` } })
      // The tab reloads itself: Electron's debugger lets go of a tab its
      // Page.reload reloads.
      yield* Effect.promise(() => first.send("Page.reload", {}, mine))
      yield* Effect.promise(() =>
        first.send("Page.reload", { ignoreCache: true }, mine)
      )
      expect(one.reloaded).toEqual(["reload", "ignoring cache"])
      expect(one.debuggee.isAttached()).toBe(true)
      // A client cannot speak in another's session.
      const refused = yield* Effect.promise(() =>
        first.send("Runtime.evaluate", { expression: "1" }, theirs)
      )
      expect(refused.error).toEqual({
        code: -32001,
        message: "Session with given id not found.",
      })
      // An event in a session goes to its client alone.
      one.emit("message", "Page.loadEventFired", { timestamp: 1 }, theirs)
      yield* Effect.promise(() =>
        second.hear((message) => message.method === "Page.loadEventFired")
      )

      // One leaves: its session goes, the tab stays debugged for the other.
      first.socket.close()
      yield* until(() => !one.sessions.has(mine))
      expect(one.debuggee.isAttached()).toBe(true)
      second.socket.close()
      yield* until(() => !one.debuggee.isAttached())
      expect(one.sessions.size).toBe(0)
    }).pipe(Effect.provide(socketsOver([one.page, two.page])))
  }
)

it.effect("an address not opened within seconds is spent", () => {
  const one = fakeTab(1)
  return Effect.gen(function* () {
    const cdp = yield* Cdp
    const late = cdp.tab(1)!
    yield* TestClock.adjust("9 seconds")
    const soon = cdp.tab(1)!
    yield* TestClock.adjust("1 second")
    expect(yield* opens(late)).toBe(false)
    expect(yield* opens(soon)).toBe(true)
  }).pipe(Effect.provide(socketsOver([one.page])))
})

it.live("no endpoint answers for the whole browser", () => {
  const one = fakeTab(1)
  return Effect.gen(function* () {
    const cdp = yield* Cdp
    const address = cdp.tab(1)!
    const port = new URL(address).port
    const http = `http://127.0.0.1:${port}`
    const secret = address.slice(address.lastIndexOf("/") + 1)
    for (const path of [
      "/json/version",
      "/json/list",
      "/json",
      `/${secret}/json/version`,
      `/${secret}/json/list`,
      `/devtools/tab/1`,
      `/${secret}/devtools/tab/1`,
    ]) {
      const answer = yield* Effect.promise(() => fetch(`${http}${path}`))
      expect(answer.status, path).toBe(404)
    }
    for (const path of [
      `/devtools/browser/banda`,
      `/${secret}/devtools/browser/banda`,
      `/devtools/page/T1`,
      `/${secret}/devtools/page/T1`,
    ])
      expect(yield* opens(`ws://127.0.0.1:${port}${path}`), path).toBe(false)
    // A web page reaches 127.0.0.1 too: a socket answers programs alone.
    const fromPage = yield* Effect.promise(() =>
      fetch(address.replace("ws:", "http:"), {
        headers: { origin: "https://example.com" },
      })
    )
    expect(fromPage.status).toBe(403)
    // Nor does a socket open another tab, or another profile.
    const client = yield* Effect.promise(() => connect(cdp.tab(1)!))
    const made = yield* Effect.promise(() =>
      client.send("Target.createTarget", { url: "https://example.com/" })
    )
    expect(made.error).toEqual({
      code: -32000,
      message: "A tab's socket sees its tab alone.",
    })
    const profile = yield* Effect.promise(() =>
      client.send("Target.createBrowserContext")
    )
    expect(profile.error).toEqual({
      code: -32000,
      message: "A tab's socket makes no profile.",
    })
    client.socket.close()
  }).pipe(Effect.provide(socketsOver([one.page])))
})

it.live(
  "a driven tab is marked and keeps drawing, until the Person stops it",
  () => {
    const one = fakeTab(1)
    const told: BrowserNews[] = []
    return Effect.gen(function* () {
      const cdp = yield* Cdp
      const client = yield* Effect.promise(() => connect(cdp.tab(1)!))
      const sessionId = yield* sessionOn(client, "T1")
      expect(told).toEqual([{ kind: "driven", from: 1, driven: true }])
      expect(one.throttled).toEqual([false])

      yield* cdp.stop(1)
      const detached = yield* Effect.promise(() =>
        client.hear((message) => message.method === "Target.detachedFromTarget")
      )
      expect(detached.params).toEqual({ sessionId, targetId: "T1" })
      expect(one.sessions.size).toBe(0)
      expect(told.at(-1)).toEqual({ kind: "driven", from: 1, driven: false })
      expect(one.throttled).toEqual([false, true])
      // The client stays, and may drive the tab again.
      const again = yield* sessionOn(client, "T1")
      expect(again).toEqual(expect.any(String))
      client.socket.close()
    }).pipe(Effect.provide(socketsOver([one.page], told)))
  }
)

it.live("a method the browser does not have is refused, as Chrome does", () => {
  const one = fakeTab(1)
  return Effect.gen(function* () {
    const cdp = yield* Cdp
    const client = yield* Effect.promise(() => connect(cdp.tab(1)!))
    const unknown = yield* Effect.promise(() => client.send("Browser.crash"))
    expect(unknown.error).toEqual({
      code: -32601,
      message: "'Browser.crash' wasn't found",
    })
    const notFlat = yield* Effect.promise(() =>
      client.send("Target.setAutoAttach", { autoAttach: true })
    )
    expect(notFlat.error).toMatchObject({ code: -32000 })
    client.socket.close()
  }).pipe(Effect.provide(socketsOver([one.page])))
})

it.live(
  "a viewport PNG uses Banda's native capture; other screenshots stay Chromium's",
  () => {
    const one = fakeTab(1)
    return Effect.gen(function* () {
      const cdp = yield* Cdp
      const client = yield* Effect.promise(() => connect(cdp.tab(1)!))
      const session = yield* sessionOn(client, "T1")
      const image = (params: object) =>
        Effect.promise(() =>
          client.send("Page.captureScreenshot", params, session)
        )
      expect(
        (yield* image({ format: "png", captureBeyondViewport: false })).result
      ).toEqual({ data: Buffer.from("native viewport").toString("base64") })
      for (const params of [
        { format: "png", captureBeyondViewport: true },
        { format: "jpeg" },
      ])
        expect((yield* image(params)).result).toEqual({
          data: Buffer.from("chromium capture").toString("base64"),
        })
      expect(one.captured).toEqual([1])
      client.socket.close()
    }).pipe(Effect.provide(socketsOver([one.page])))
  }
)

it.live(
  "a client that stops reading a while hears all it was sent, in order",
  () => {
    const one = fakeTab(1)
    return Effect.gen(function* () {
      const cdp = yield* Cdp
      const client = yield* Effect.promise(() => stalling(cdp.tab(1)!))
      const session = yield* sessionOn(client, "T1")
      client.pause()
      // Some 8 MB, well below what a client may leave unread.
      for (let n = 0; n < 40; n++)
        one.emit("message", "Page.screencastFrame", { n, data: FRAME }, session)
      yield* Effect.sleep("200 millis")
      client.resume()
      yield* until(() => framesOf(client).length === 40)
      expect(framesOf(client)).toEqual([...Array(40).keys()])
      expect(client.closed()).toBe(false)
      expect(one.sessions).toEqual(new Set([session]))
      // One message larger than a client may leave unread goes whole to
      // one that reads.
      one.emit(
        "message",
        "Network.dataReceived",
        { data: FRAME.repeat(700) },
        session
      )
      // And what comes right after it, while it is still being read.
      one.emit("message", "Page.screencastFrame", { n: 40, data: "" }, session)
      yield* until(() => framesOf(client).length === 41)
      expect(
        client.heard.some((each) => each.method === "Network.dataReceived")
      ).toBe(true)
      expect(client.closed()).toBe(false)
      client.end()
    }).pipe(Effect.provide(socketsOver([one.page])))
  },
  30_000
)

it.live(
  "a client that leaves too much unread is cut, and its session on the tab ends",
  () => {
    const one = fakeTab(1)
    return Effect.gen(function* () {
      const cdp = yield* Cdp
      const client = yield* Effect.promise(() => stalling(cdp.tab(1)!))
      const session = yield* sessionOn(client, "T1")
      client.pause()
      // Some 160 MB: more than a client may have waiting for it.
      for (let n = 0; n < 800; n++)
        one.emit("message", "Page.screencastFrame", { n, data: FRAME }, session)
      yield* until(() => one.sessions.size === 0)
      expect(one.debuggee.isAttached()).toBe(false)
      client.resume()
      yield* until(client.closed)
      // What it heard before the cut came in order, and none after it.
      const heard = framesOf(client)
      expect(heard).toEqual([...Array(heard.length).keys()])
      expect(heard.length).toBeLessThan(800)
    }).pipe(Effect.provide(socketsOver([one.page])))
  },
  30_000
)

it.live("a tab that is gone is no target any more", () => {
  const one = fakeTab(1)
  return Effect.gen(function* () {
    const cdp = yield* Cdp
    const client = yield* Effect.promise(() => connect(cdp.tab(1)!))
    yield* sessionOn(client, "T1")
    one.close()
    const refused = yield* Effect.promise(() =>
      client.send("Target.attachToTarget", { targetId: "T1", flatten: true })
    )
    expect(refused.error).toEqual({
      code: -32000,
      message: "No target with given id found",
    })
    client.socket.close()
  }).pipe(Effect.provide(socketsOver([one.page])))
})
