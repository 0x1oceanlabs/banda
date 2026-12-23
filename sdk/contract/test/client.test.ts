/**
 * The client's promises without an engine: a scripted socket stands in,
 * so a test can break the connection exactly where it wants to.
 */
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import {
  type Code,
  Engine,
  Lost,
  notDone,
  outcome,
  PING,
  type Ping,
  PROTOCOL,
  Refused,
  Unreachable,
} from "../src/index"
import { PROTOCOL_RANGE } from "../src/generated/PROTOCOL_RANGE"

type Frame = { [key: string]: unknown }

/** A WebSocket the test drives: it records what the client sends. */
class Socket {
  static made: Socket[] = []
  sent: Frame[] = []
  onopen: (() => void) | null = null
  onmessage: ((message: { data: string }) => void) | null = null
  onclose: (() => void) | null = null
  readonly url: string
  constructor(url: string) {
    this.url = url
    Socket.made.push(this)
  }
  send(text: string) {
    this.sent.push(JSON.parse(text))
  }
  close() {
    this.onclose?.()
  }
  /** The engine's side: answer the hello. */
  welcome() {
    this.onopen?.()
    this.say({ type: "welcome", engine: "test", modules: ["agents"] })
  }
  /** The streams the client asked for. */
  streams() {
    return this.sent.filter((frame) => frame.type === "stream")
  }
  say(frame: Frame) {
    this.onmessage?.({ data: JSON.stringify(frame) })
  }
}

const address = async () => ({ url: "ws://engine", secret: "s" })

beforeEach(() => {
  Socket.made = []
  vi.useFakeTimers()
  vi.stubGlobal("WebSocket", Socket)
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

const flush = () => vi.advanceTimersByTimeAsync(0)

test("what the client follows and hears goes with its hello, before the engine's welcome, and what joins after goes at once", async () => {
  const engine = new Engine(address)
  engine.follow(
    "project",
    3,
    {},
    () => {},
    () => {}
  )
  await flush()
  const socket = Socket.made[0]
  socket.onopen?.()
  // One round trip less: nothing waits for the welcome.
  expect(socket.sent.map((frame) => frame.type)).toEqual(["hello", "subscribe"])
  expect(socket.sent[1]).toMatchObject({ project: "project", after: 3 })
  const stop = engine.follow(
    "project",
    0,
    {},
    () => {},
    () => {}
  )
  expect(socket.sent.map((frame) => frame.type)).toEqual([
    "hello",
    "subscribe",
    "subscribe",
  ])
  stop()
  expect(socket.sent.at(-1)).toMatchObject({ type: "unsubscribe" })
  socket.say({ type: "welcome", engine: "test", modules: ["agents"] })
  expect(engine.status.state).toBe("open")
  // Nothing is said twice once the welcome comes.
  expect(socket.sent).toHaveLength(4)
  engine.close()
})

test("a command that broke off goes again with the same command ID", async () => {
  const engine = new Engine(address)
  await flush()
  const first = Socket.made[0]
  first.welcome()
  expect(first.sent[0]).toMatchObject({
    type: "hello",
    protocol: PROTOCOL,
    protocols: PROTOCOL_RANGE,
    token: "s",
    strict: true,
    pongs: true,
  })

  const answer = engine.command("agents.send", { text: "hi" }, "project")
  await flush()
  const call = first.sent[1]
  expect(call).toMatchObject({ type: "call", method: "agents.send" })
  first.close()

  await vi.advanceTimersByTimeAsync(250)
  const second = Socket.made[1]
  second.welcome()
  await flush()
  const again = second.sent[1]
  expect(again).toMatchObject({ type: "call", method: "agents.send" })
  expect(again.command).toBe(call.command)
  second.say({ type: "result", id: again.id, ok: { done: true } })
  await expect(answer).resolves.toEqual({ done: true })
  engine.close()
})

test("a command that may take so long goes with no time until a pong said the engine's clock, and never with less than it was given, however late that pong came; sent again it keeps its time, and past it does not go", async () => {
  const engine = new Engine(address, {
    ping: { every: 15_000, quiet: 60_000, within: 3_000 },
  })
  await flush()
  const stop = (within: number, command?: string) =>
    engine.commandAt("agents.stop", { turn: "u1" }, "project", command, {
      within,
    })
  const pinged = (socket: Socket) =>
    socket.sent.findLast(({ type }) => type === "ping")!
  // The time it goes with, by an engine whose clock is `ahead`.
  const given = async (socket: Socket, ahead: number) => {
    void stop(45_000).catch(() => undefined)
    await flush()
    const until = socket.sent.at(-1)!.not_after as number | undefined
    return until === undefined ? undefined : until - (Date.now() + ahead)
  }
  const [first] = Socket.made
  first.welcome()
  // Pinged as it opens, and not heard yet.
  expect(await given(first, 0)).toBeUndefined()
  const pong = { type: "pong", id: pinged(first).id }
  first.say({ ...pong, time: Date.now() + 5_000 })
  expect(await given(first, 5_000)).toBe(45_000)

  // Said at once, and held by the road for 14 s on its way back.
  await vi.advanceTimersByTimeAsync(15_000)
  const held = { type: "pong", id: pinged(first).id, time: Date.now() + 5_000 }
  await vi.advanceTimersByTimeAsync(14_000)
  first.say(held)
  expect(await given(first, 5_000)).toBe(45_000)

  // The link breaks and comes back: those on their way go again at once,
  // each until its own time, and not one that is past it.
  const calls = (socket: Socket) =>
    socket.sent.filter(({ type }) => type === "call")
  const refused = expect(stop(100, "late")).rejects.toMatchObject({
    may_have_run: true,
  })
  await flush()
  const went = calls(first)
  first.close()
  await vi.advanceTimersByTimeAsync(250)
  const second = Socket.made[1]
  second.welcome()
  await flush()
  await refused
  expect(calls(second).map((call) => [call.command, call.not_after])).toEqual(
    went
      .filter(({ command }) => command !== "late")
      .map((call) => [call.command, expect.any(Number)])
  )
  // One that waits for a connection says it did not go as its time is past.
  second.close()
  const unsent = expect(stop(100)).rejects.toMatchObject({
    may_have_run: false,
  })
  await vi.advanceTimersByTimeAsync(100)
  await unsent
  await vi.advanceTimersByTimeAsync(1_000)
  const third = Socket.made.at(-1)!
  expect(third).not.toBe(second)
  third.welcome()
  // The clock was set meanwhile, and the ping as it opens says so.
  third.say({ type: "pong", id: pinged(third).id, time: Date.now() - 90_000 })
  expect(await given(third, -90_000)).toBe(45_000)
  engine.close()
})

test("commands asked as the connection is down go in their order, one with a time too", async () => {
  const engine = new Engine(address)
  const asked = [
    engine.commandAt("agents.stop", { turn: "u1" }, "project", "stop", {
      within: 45_000,
    }),
    engine.command("agents.send", { text: "hi" }, "project", "send"),
  ]
  for (const one of asked) one.catch(() => undefined)
  await flush()
  const [socket] = Socket.made
  socket.welcome()
  await flush()
  expect(socket.sent.flatMap(({ command }) => command ?? [])).toEqual([
    "stop",
    "send",
  ])
  engine.close()
})

test("a command gives up after three tries, and says that it may have run, of the machine it was for, unless it never went", async () => {
  const arc = { unreachable: () => new Unreachable("arc", "arc is away") }
  for (const [options, name] of [
    [{}, "Lost"],
    [arc, "Unreachable"],
  ] as const) {
    const engine = new Engine(address, options)
    const answer = engine.command("agents.send", { text: "hi" }, "project")
    answer.catch(() => {})
    for (let attempt = 0; attempt < 3; attempt++) {
      await vi.advanceTimersByTimeAsync(5_000)
      const socket = Socket.made.at(-1)!
      socket.welcome()
      await flush()
      socket.close()
    }
    await expect(answer).rejects.toMatchObject({ name, may_have_run: true })
    engine.close()
    const unsent = engine.command("agents.send", { text: "ho" }, "project")
    await expect(unsent).rejects.toMatchObject({
      name: "Lost",
      may_have_run: false,
    })
  }
})

test("a command sent once fails as the connection breaks and is not sent again, while a plain one is", async () => {
  const engine = new Engine(address)
  await flush()
  const first = Socket.made[0]
  first.welcome()
  const once = engine.commandAt(
    "agents.read",
    { thread: "t1" },
    "project",
    undefined,
    { once: true }
  )
  const plain = engine.commandAt("agents.send", { text: "hi" }, "project")
  // How the break leaves it, without an unheard rejection.
  let ended: unknown = "waiting"
  void once.then(
    () => (ended = "answered"),
    (error: unknown) => (ended = error)
  )
  await flush()
  const [read, send] = first.sent.slice(1)
  expect(read).toMatchObject({ type: "call", method: "agents.read" })
  expect(send).toMatchObject({ type: "call", method: "agents.send" })
  first.close()
  await flush()
  // It fails as the connection breaks, not once the engine is back.
  expect(ended).toBeInstanceOf(Lost)
  // One made while the engine is away fails at once: it goes now or not.
  await expect(
    engine.commandAt("agents.unread", { thread: "t1" }, "project", undefined, {
      once: true,
    })
  ).rejects.toBeInstanceOf(Lost)

  await vi.advanceTimersByTimeAsync(250)
  const second = Socket.made[1]
  second.welcome()
  await flush()
  // The plain one goes again, with its own command ID; neither sent
  // once does.
  const again = second.sent.slice(1)
  expect(again).toEqual([
    expect.objectContaining({ method: "agents.send", command: send.command }),
  ])
  second.say({ type: "result", id: again[0].id, ok: { thread: "t2" }, at: 3 })
  await expect(plain).resolves.toEqual({ answer: { thread: "t2" }, at: 3 })
  engine.close()
})

test("a read says when it was so: by the engine's as_of, or as it came from an engine that says none", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.welcome()
  const said = engine.read("projects.list", {})
  const older = engine.read("projects.list", {})
  await flush()
  const [first, second] = socket.sent.slice(1)
  socket.say({ type: "result", id: first.id, ok: [], as_of: { at: 1_000 } })
  socket.say({ type: "result", id: second.id, ok: [] })
  await expect(said).resolves.toEqual({ value: [], as_of: 1_000 })
  await expect(older).resolves.toEqual({ value: [], as_of: Date.now() })
  // A call that acts is no read: its outcome is what it says.
  // @ts-expect-error terminal.open acts
  void (() => engine.read("terminal.open", {} as never))
  engine.close()
})

test("an act comes to done, refused, or may have run, and never throws one of them", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.welcome()
  const send = (text: string) =>
    outcome(engine.command("agents.send", { text }, "project"))
  const [done, refused, went] = [send("a"), send("b"), send("c")]
  const once = outcome(
    engine.commandAt("agents.read", { thread: "t1" }, "project", undefined, {
      once: true,
    })
  )
  await flush()
  const [a, b, c] = socket.sent.slice(1)
  socket.say({ type: "result", id: a.id, ok: { thread: "t" } })
  const no = { code: "conflict", message: "Not now." }
  socket.say({ type: "result", id: b.id, error: no })
  const cut = { code: "may_have_run", message: "Cut short." }
  socket.say({ type: "result", id: c.id, error: cut })
  await expect(done).resolves.toEqual({
    outcome: "done",
    value: { thread: "t" },
  })
  const refusal = await refused
  expect(refusal).toMatchObject({ outcome: "refused", error: { refusal: no } })
  expect(refusal.outcome !== "done" && refusal.error).toBeInstanceOf(Refused)
  await expect(went).resolves.toMatchObject({ outcome: "may_have_run" })
  // One on its way as the connection broke may have run too.
  socket.close()
  const lost = await once
  expect(lost.outcome).toBe("may_have_run")
  expect(lost.outcome !== "done" && lost.error).toBeInstanceOf(Lost)
  // An error no engine gave is no outcome: it is thrown.
  await expect(outcome(Promise.reject(new TypeError("a bug")))).rejects.toThrow(
    "a bug"
  )
  engine.close()
})

test("a subscription follows on after a reconnect from the last event it heard", async () => {
  const engine = new Engine(address)
  await flush()
  Socket.made[0].welcome()
  const heard: number[] = []
  engine.follow(
    "project",
    4,
    {},
    (event) => heard.push(event.seq),
    () => {}
  )
  const subscribe = Socket.made[0].sent[1]
  expect(subscribe).toMatchObject({ type: "subscribe", after: 4 })
  for (const seq of [5, 6, 6]) {
    Socket.made[0].say({
      type: "event",
      subscription: subscribe.id,
      event: { seq },
    })
  }
  Socket.made[0].close()

  await vi.advanceTimersByTimeAsync(250)
  Socket.made[1].welcome()
  expect(Socket.made[1].sent[1]).toMatchObject({
    type: "subscribe",
    id: subscribe.id,
    after: 6,
  })
  Socket.made[1].say({
    type: "event",
    subscription: subscribe.id,
    event: { seq: 7 },
  })
  expect(heard).toEqual([5, 6, 7])
  engine.close()
})

test("a subscription asks to be told how far it passed the log, and a reconnect follows on from there; an older place moves nothing (#4865)", async () => {
  const engine = new Engine(address)
  await flush()
  Socket.made[0].welcome()
  const heard: number[] = []
  engine.follow(
    "project",
    4,
    {},
    (event) => heard.push(event.seq),
    () => {}
  )
  const subscribe = Socket.made[0].sent[1]
  expect(subscribe).toMatchObject({ type: "subscribe", after: 4, passed: true })
  const say = (frame: object) =>
    Socket.made.at(-1)!.say({ subscription: subscribe.id, ...frame })
  say({ type: "event", event: { seq: 5 } })
  say({ type: "passed", at: 1_005 })
  say({ type: "passed", at: 900 })
  Socket.made[0].close()

  await vi.advanceTimersByTimeAsync(250)
  Socket.made[1].welcome()
  expect(Socket.made[1].sent[1]).toMatchObject({
    type: "subscribe",
    id: subscribe.id,
    after: 1_005,
  })
  say({ type: "event", event: { seq: 1_006 } })
  expect(heard).toEqual([5, 1_006])
  engine.close()
})

test("a follower of a view says so, and a reconnect far behind ends it to read the view again; one with the events alone says nothing (#4826)", async () => {
  const engine = new Engine(address)
  await flush()
  Socket.made[0].welcome()
  const ended: string[] = []
  engine.follow(
    "project",
    4,
    {},
    () => {},
    () => ended.push("view"),
    {
      view: true,
    }
  )
  engine.follow(
    "project",
    4,
    {},
    () => {},
    () => ended.push("events")
  )
  const [, view, events] = Socket.made[0].sent
  expect(view).toMatchObject({ type: "subscribe", after: 4, view: true })
  expect(events).not.toHaveProperty("view")
  Socket.made[0].close()

  // Back, the view's follower says so again, and the engine's `resync`
  // ends it alone.
  await vi.advanceTimersByTimeAsync(250)
  Socket.made[1].welcome()
  expect(Socket.made[1].sent[1]).toMatchObject({ id: view.id, view: true })
  Socket.made[1].say({ type: "resync", subscription: view.id })
  expect(ended).toEqual(["view"])
  engine.close()
})

const forbidden = { code: "forbidden", message: "A viewer reads." }

test("a stream the engine ends later, as a role no more reaches it, says why; one that acts may have run", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.welcome()
  const ends: unknown[] = []
  const end = (refusal: unknown) => ends.push(refusal)
  const error = forbidden
  const ended = async (method: "terminal.calls" | "files.move") => {
    engine.stream("project", method, {} as never, () => {}, end)
    await flush()
    const { id } = socket.sent.find((frame) => frame.method === method)!
    socket.say({ type: "result", id, ok: { stream: id } })
    expect(ends).toEqual([])
    socket.say({ type: "result", id, error })
    return ends.pop()
  }
  expect(await ended("terminal.calls")).toEqual(error)
  expect(await ended("files.move")).toEqual({
    code: "may_have_run",
    message: "A viewer reads. What was asked may have been done.",
  })
  engine.close()
})

test("a stream a role refused is kept, and heard once the engine opens it; its caller hears why once", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.welcome()
  const heard: unknown[] = []
  const stop = engine.stream(
    "project",
    "terminal.calls",
    {},
    (piece) => heard.push(piece),
    (refusal) => heard.push(refusal)
  )
  const { id } = socket.streams()[0]
  expect(socket.streams()[0]).toMatchObject({ again: true })
  socket.say({ type: "result", id, error: forbidden })
  // Raised twice, and cut between: asked again only as it was heard.
  for (const one of [1, 2]) {
    expect(socket.streams()).toHaveLength(one)
    expect(heard.splice(0)).toEqual([forbidden])
    socket.say({ type: "result", id, ok: { stream: id } })
    socket.say({ type: "piece", stream: id, data: one })
    expect(heard.splice(0)).toEqual([one])
    socket.say({ type: "result", id, error: forbidden })
    socket.say({ type: "result", id, error: forbidden })
  }
  expect(socket.streams().map((frame) => frame.id)).toEqual([id, id, id])
  expect(heard.splice(0)).toEqual([forbidden])
  // Refused for another reason, it is over.
  const gone = { code: "not_found", message: "It is gone." }
  socket.say({ type: "result", id, error: gone })
  socket.say({ type: "result", id, ok: { stream: id } })
  socket.say({ type: "piece", stream: id, data: 3 })
  expect(heard).toEqual([gone])
  stop()
  expect(socket.sent.at(-1)).toMatchObject({ type: "stream" })
  engine.close()
})

test("a stream a role refused is let go by its caller, and asked again by the next connection, as an engine from before keeps none", async () => {
  const engine = new Engine(address)
  await flush()
  const first = Socket.made[0]
  first.welcome()
  const heard: unknown[] = []
  const hear = () =>
    engine.stream(
      "project",
      "terminal.calls",
      {},
      (piece) => heard.push(piece),
      (refusal) => heard.push(refusal)
    )
  const [stop] = [hear(), hear()]
  const [one, two] = first.streams()
  for (const { id } of [one, two])
    first.say({ type: "result", id, error: forbidden })
  stop()
  expect(first.sent.at(-1)).toMatchObject({
    type: "unsubscribe",
    subscription: one.id,
  })
  expect(heard.splice(0)).toEqual([forbidden, forbidden])
  first.close()
  await vi.advanceTimersByTimeAsync(250)
  const second = Socket.made[1]
  second.welcome()
  const asked = second.streams()
  expect(asked.map((frame) => frame.id)).toEqual([two.id])
  // Refused still, it is not said a second time; let in, it is heard.
  second.say({ type: "result", id: two.id, error: forbidden })
  expect(heard).toEqual([])
  second.say({ type: "result", id: two.id, ok: { stream: two.id } })
  second.say({ type: "piece", stream: two.id, data: "said" })
  expect(heard).toEqual(["said"])
  engine.close()
})

test("a stream cut as it is heard is asked again from what it heard", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.welcome()
  let at = 0
  engine.stream(
    "project",
    "terminal.watch",
    () => ({ terminal: "t", after: at }) as never,
    () => at++,
    () => {}
  )
  const { id } = socket.streams()[0]
  socket.say({ type: "result", id, ok: { stream: id } })
  socket.say({ type: "piece", stream: id, data: "a" })
  socket.say({ type: "result", id, error: forbidden })
  expect(socket.streams().map((frame) => frame.params)).toMatchObject([
    { after: 0 },
    { after: 1 },
  ])
  engine.close()
})

test("a stream that acts, or is heard once, is never kept nor asked again", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.welcome()
  const ends = vi.fn()
  engine.stream("project", "files.move", {} as never, () => {}, ends)
  engine.stream("project", "terminal.calls", {}, () => {}, ends, { once: true })
  await flush()
  expect(socket.streams()).toHaveLength(2)
  // Refused as it is asked, and cut once it opened.
  for (const { id, ...frame } of socket.streams()) {
    expect(frame).not.toHaveProperty("again")
    if (frame.method === "files.move")
      socket.say({ type: "result", id, ok: { stream: id } })
    socket.say({ type: "result", id, error: forbidden })
    // Nothing of it is heard after.
    socket.say({ type: "result", id, error: forbidden })
  }
  expect(ends).toHaveBeenCalledTimes(2)
  expect(socket.streams()).toHaveLength(2)
  socket.close()
  await vi.advanceTimersByTimeAsync(250)
  Socket.made[1].welcome()
  expect(Socket.made[1].sent.map((frame) => frame.type)).toEqual(["hello"])
  engine.close()
})

test("the status says whether the engine's fence holds, as its welcome does", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.onopen?.()
  const fence = { fence: "holds", layers: ["namespaces", "landlock"] }
  socket.say({ type: "welcome", engine: "test", modules: [], boot: "b", fence })
  expect(engine.status).toMatchObject({ state: "open", fence })
  engine.close()

  const older = new Engine(address)
  await flush()
  Socket.made[1].welcome()
  expect(older.status.state).toBe("open")
  expect(older.status).not.toHaveProperty("fence")
  older.close()
})

test("the status names the machine, as its welcome does", async () => {
  const engine = new Engine(address)
  await flush()
  const socket = Socket.made[0]
  socket.onopen?.()
  const named = { name: "arc", icon: "server" }
  socket.say({ type: "welcome", engine: "test", modules: [], boot: "b", named })
  expect(engine.status).toMatchObject({ state: "open", named })
  engine.close()

  const older = new Engine(address)
  await flush()
  Socket.made[1].welcome()
  expect(older.status).not.toHaveProperty("named")
  older.close()
})

test("the status says which Banda the engine is, and none for a word this build does not know", async () => {
  const said = async (channel: string, at: number) => {
    const engine = new Engine(address)
    await flush()
    const socket = Socket.made[at]
    socket.onopen?.()
    socket.say({
      type: "welcome",
      engine: "test",
      modules: [],
      boot: "b",
      channel,
    })
    const status = engine.status
    engine.close()
    return status
  }
  expect(await said("dev", 0)).toMatchObject({ state: "open", channel: "dev" })
  for (const [at, word] of ["nightly", "constructor"].entries())
    expect(await said(word, at + 1)).not.toHaveProperty("channel")
})

test("an engine that refuses the secret it welcomed started again: the client asks its address again, and a secret never welcomed stays refused", async () => {
  let secret = "old"
  const engine = new Engine(async () => ({ url: "ws://engine", secret }))
  await flush()
  Socket.made[0].welcome()
  expect(engine.status.state).toBe("open")
  // The engine started again under a new secret, on the same port: the
  // address still names the old one for a while.
  Socket.made[0].close()
  await vi.advanceTimersByTimeAsync(250)
  const stale = Socket.made[1]
  stale.onopen?.()
  expect(stale.sent[0]).toMatchObject({ type: "hello", token: "old" })
  const no = {
    code: "forbidden",
    message: "The first frame must be hello with a token this engine knows.",
  }
  stale.say({ type: "goodbye", reason: no })
  expect(engine.status.state).toBe("lost")
  // Then it names the new one.
  secret = "new"
  await vi.advanceTimersByTimeAsync(500)
  const fresh = Socket.made[2]
  fresh.welcome()
  expect(fresh.sent[0]).toMatchObject({ type: "hello", token: "new" })
  expect(engine.status.state).toBe("open")
  engine.close()

  // A secret it was never welcomed with is refused for good.
  const stranger = new Engine(async () => ({
    url: "ws://engine",
    secret: "wrong",
  }))
  await flush()
  const door = Socket.made.at(-1)!
  door.onopen?.()
  door.say({ type: "goodbye", reason: no })
  expect(stranger.status.state).toBe("refused")
  stranger.close()
})

test("a refusal by a code this build does not know may have run, and one it knows says itself", () => {
  const came = (code: string) =>
    notDone(new Refused({ code: code as Code, message: "" }))?.outcome
  // A newer Banda's, as of something half done (#3807); and a word every
  // object has.
  expect(came("half_done")).toBe("may_have_run")
  expect(came("constructor")).toBe("may_have_run")
  expect(came("may_have_run")).toBe("may_have_run")
  expect(came("busy")).toBe("refused")
})

test("a call the engine never took, as it said goodbye by a code this build does not know, was not done", async () => {
  const engine = new Engine(address)
  await flush()
  Socket.made[0].say({
    type: "goodbye",
    reason: { code: "half_done", message: "Not now." },
  })
  await flush()
  await expect(
    outcome(engine.command("agents.send", { text: "hi" }, "project"))
  ).resolves.toMatchObject({
    outcome: "refused",
    error: { message: "Not now.", unsent: true },
  })
  engine.close()
})

test("an act cut off on its way, whose engine then says goodbye, may have run", async () => {
  const engine = new Engine(address)
  await flush()
  const first = Socket.made[0]
  first.welcome()
  const act = outcome(engine.command("agents.send", { text: "hi" }, "project"))
  await flush()
  expect(first.sent[1]).toMatchObject({ method: "agents.send" })
  first.close()
  await vi.advanceTimersByTimeAsync(250)
  // Back as another version, it refuses the window, not the act.
  Socket.made[1].onopen?.()
  Socket.made[1].say({
    type: "goodbye",
    reason: { code: "protocol", message: "This window is older." },
  })
  await expect(act).resolves.toMatchObject({
    outcome: "may_have_run",
    error: {
      message: "This window is older. What was asked may have been done.",
      unsent: false,
    },
  })
  engine.close()
})

/** The engine answers the last ping on `socket`. */
const pong = (socket: Socket) => {
  const ping = socket.sent.findLast(({ type }) => type === "ping")!
  socket.say({ type: "pong", id: ping.id, time: 0 })
}

/** Another machine's engine, pinged each second. */
const pinged = (ping: Ping = { every: 1_000, quiet: 60_000, within: 500 }) =>
  new Engine(address, {
    unreachable: () => new Unreachable("arc", "arc is away"),
    ping,
  })

test("a connection that says nothing for two pings is let go and another made: stale until heard, a read goes again, what it follows goes on from its last event, and an act goes no more", async () => {
  const engine = pinged()
  const said: boolean[] = []
  engine.watchStale((stale) => said.push(stale))
  await flush()
  const first = Socket.made[0]
  // A dead road never says the connection closed.
  first.close = () => {}
  first.welcome()
  engine.follow(
    "project",
    3,
    {},
    () => {},
    () => {}
  )
  const event = { seq: 7, type: "x", data: {} }
  first.say({ type: "event", subscription: first.sent.at(-1)!.id, event })
  const read = engine.call("projects.list", {})
  const act = expect(
    engine.command("agents.send", { text: "hi" }, "project")
  ).rejects.toMatchObject({ name: "Unreachable", may_have_run: true })
  await flush()

  await vi.advanceTimersByTimeAsync(2_999)
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])
  await vi.advanceTimersByTimeAsync(1)
  expect([engine.stale, engine.status.state]).toEqual([true, "lost"])
  await act

  await vi.advanceTimersByTimeAsync(250)
  expect(Socket.made).toHaveLength(2)
  const second = Socket.made[1]
  // What the old one says now is heard no more.
  first.say({ type: "pong", id: 1, time: 0 })
  expect(engine.stale).toBe(true)
  second.welcome()
  await flush()
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])
  expect(said).toEqual([true, false])
  expect(second.sent.map((frame) => frame.method ?? frame.type)).toEqual([
    "hello",
    "subscribe",
    "ping",
    "projects.list",
  ])
  expect(second.sent[1]).toMatchObject({ project: "project", after: 7 })
  second.say({ type: "result", id: second.sent[3].id, ok: [] })
  await expect(read).resolves.toEqual([])
  engine.close()
})

test("a connection that never says welcome is let go in as long, and tried again, waiting longer each time; one refused is not", async () => {
  const engine = pinged()
  await flush()
  Socket.made[0].onopen?.()
  await vi.advanceTimersByTimeAsync(3_000)
  expect(engine.status).toEqual({ state: "lost", retryIn: 250 })
  await vi.advanceTimersByTimeAsync(250)
  expect(Socket.made).toHaveLength(2)
  await vi.advanceTimersByTimeAsync(3_000)
  expect(engine.status).toEqual({ state: "lost", retryIn: 500 })
  expect(engine.stale).toBe(true)
  await vi.advanceTimersByTimeAsync(500)
  const third = Socket.made[2]
  third.close = () => {}
  third.say({ type: "goodbye", reason: { code: "protocol", message: "Old" } })
  expect(engine.status.state).toBe("refused")
  await vi.advanceTimersByTimeAsync(60_000)
  expect(engine.status.state).toBe("refused")
  expect(Socket.made).toHaveLength(3)
  engine.close()
})

test("a read cut off as its large answer came gets twice as long the next time, a pong between or not, and once answered a silent connection is let go as soon as at first", async () => {
  const engine = pinged()
  await flush()
  const read = engine.call("projects.list", {})
  Socket.made[0].welcome()
  await vi.advanceTimersByTimeAsync(3_250)
  const second = Socket.made[1]
  second.welcome()
  await flush()
  // The engine still works on it, and answers a ping; then the answer
  // holds the next. Stale as soon as before, but its connection stays.
  await vi.advanceTimersByTimeAsync(1_000)
  pong(second)
  await vi.advanceTimersByTimeAsync(4_999)
  expect([engine.stale, engine.status.state]).toEqual([true, "open"])
  const asked = second.sent.find(({ method }) => method === "projects.list")!
  second.say({ type: "result", id: asked.id, ok: [] })
  await expect(read).resolves.toEqual([])
  expect(engine.stale).toBe(false)
  // Answered, the ping behind it too, it is let go as soon as at first.
  pong(second)
  await vi.advanceTimersByTimeAsync(3_250)
  expect(Socket.made).toHaveLength(3)
  engine.close()
})

test("a read cut off again and again is given twice as long each time, until its answer comes", async () => {
  const engine = pinged()
  await flush()
  const read = engine.call("projects.list", {})
  for (const lives of [3_000, 5_000, 9_000, 17_000]) {
    Socket.made.at(-1)!.welcome()
    await vi.advanceTimersByTimeAsync(lives - 1)
    expect(engine.status.state).toBe("open")
    await vi.advanceTimersByTimeAsync(251)
  }
  const last = Socket.made.at(-1)!
  last.welcome()
  await vi.advanceTimersByTimeAsync(30_000)
  expect([engine.stale, engine.status.state]).toEqual([true, "open"])
  const asked = last.sent.find(({ method }) => method === "projects.list")!
  last.say({ type: "result", id: asked.id, ok: [] })
  await expect(read).resolves.toEqual([])
  engine.close()
})

test("a read asked as the engine is heard to go stale goes on the next connection", async () => {
  const engine = pinged()
  let read: Promise<unknown> | undefined
  engine.watchStale((stale) => {
    if (stale) read = engine.call("projects.list", {})
  })
  await flush()
  Socket.made[0].welcome()
  await vi.advanceTimersByTimeAsync(3_250)
  const next = Socket.made[1]
  next.welcome()
  await flush()
  const asked = next.sent.find(({ method }) => method === "projects.list")!
  next.say({ type: "result", id: asked.id, ok: [] })
  await expect(read).resolves.toEqual([])
  engine.close()
})

test("a connection given much to send is let go only once a slow link had the time for it, and as soon as at first once that was taken", async () => {
  const engine = pinged()
  await flush()
  const first = Socket.made[0]
  first.welcome()
  // 5 s of a slow link's.
  const image = "x".repeat(250_000)
  const sent = engine.command("agents.send", { text: image }, "project")
  const failed = expect(sent).rejects.toMatchObject({ may_have_run: true })
  await flush()
  await vi.advanceTimersByTimeAsync(3_000)
  await failed
  await vi.advanceTimersByTimeAsync(3_000)
  expect([engine.stale, engine.status.state]).toEqual([true, "open"])
  // It arrived, and with it the ping behind it.
  pong(first)
  expect(engine.stale).toBe(false)
  await vi.advanceTimersByTimeAsync(3_000)
  expect([engine.stale, engine.status.state]).toEqual([true, "lost"])
  engine.close()
})

test("a connection that lived long and died earns the next no longer wait once that is heard past the silence", async () => {
  const engine = pinged()
  await flush()
  const lives = async (socket: Socket, seconds: number) => {
    socket.welcome()
    for (let at = 0; at < seconds; at++) {
      await vi.advanceTimersByTimeAsync(1_000)
      pong(socket)
    }
  }
  await lives(Socket.made[0], 60)
  // The machine sleeps, and wakes to a dead road.
  vi.setSystemTime(Date.now() + 8 * 60 * 60_000)
  await vi.advanceTimersByTimeAsync(3_250)
  await lives(Socket.made[1], 5)
  await vi.advanceTimersByTimeAsync(3_000)
  expect(engine.status.state).toBe("lost")
  engine.close()
})

test("a road that dies soon after each welcome is let go in four times as long at most", async () => {
  const engine = pinged()
  await flush()
  for (const lives of [3_000, 5_000, 9_000, 9_000]) {
    const socket = Socket.made.at(-1)!
    socket.welcome()
    await vi.advanceTimersByTimeAsync(lives - 1)
    expect(engine.status.state).toBe("open")
    await vi.advanceTimersByTimeAsync(1)
    expect(engine.status).toEqual({ state: "lost", retryIn: 250 })
    await vi.advanceTimersByTimeAsync(250)
  }
  engine.close()
})

test("closed while it waits for another connection, what waits for it fails", async () => {
  const engine = pinged()
  await flush()
  Socket.made[0].welcome()
  const read = expect(engine.call("projects.list", {})).rejects.toBeInstanceOf(
    Lost
  )
  await vi.advanceTimersByTimeAsync(3_000)
  expect(engine.status.state).toBe("lost")
  const later = expect(engine.call("projects.list", {})).rejects.toBeInstanceOf(
    Lost
  )
  engine.close()
  await Promise.all([read, later])
})

test("an act that asked first and heard nothing in time ends no connection, and a client that does not ping keeps a silent one", async () => {
  const asks = new Engine(address, {
    unreachable: () => new Unreachable("arc", "arc is away"),
    ping: { every: 60_000, quiet: 100, within: 500 },
  })
  const plain = new Engine(address)
  await flush()
  for (const socket of Socket.made) socket.welcome()
  await vi.advanceTimersByTimeAsync(200)
  const act = expect(
    asks.command("agents.send", { text: "hi" }, "project")
  ).rejects.toMatchObject({ name: "Unreachable", may_have_run: false })
  await vi.advanceTimersByTimeAsync(500)
  await act
  expect([asks.stale, asks.status.state]).toEqual([true, "open"])
  asks.close()
  await vi.advanceTimersByTimeAsync(600_000)
  expect([plain.stale, plain.status.state]).toEqual([false, "open"])
  expect(Socket.made).toHaveLength(2)
  plain.close()
})

/** One pinged as a window does, open, its first ping answered. */
async function shownAgain() {
  const engine = pinged(PING)
  await flush()
  const [socket] = Socket.made
  // A dead road never says the connection closed.
  socket.close = () => {}
  socket.welcome()
  pong(socket)
  return { engine, socket }
}

test("checked as its page is shown again, a silent connection is let go in 3 s, not 45, and another made; a read on its way goes again (#4471)", async () => {
  const { engine } = await shownAgain()
  await vi.advanceTimersByTimeAsync(PING.quiet)
  const read = engine.call("projects.list", {})
  await flush()
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within - 1)
  expect([engine.stale, Socket.made.length]).toEqual([false, 1])
  await vi.advanceTimersByTimeAsync(1)
  expect([engine.stale, engine.status.state]).toEqual([true, "lost"])
  await vi.advanceTimersByTimeAsync(250)
  const second = Socket.made[1]
  second.welcome()
  await flush()
  expect(engine.stale).toBe(false)
  const asked = second.sent.find(({ method }) => method === "projects.list")!
  second.say({ type: "result", id: asked.id, ok: [] })
  await expect(read).resolves.toEqual([])
  engine.close()
})

test("checked, a connection heard a moment ago or that answers stays as it is, and one stale already is let go at once", async () => {
  const { engine, socket } = await shownAgain()
  const pings = () => socket.sent.filter(({ type }) => type === "ping").length
  engine.check()
  await flush()
  expect(pings()).toBe(1)
  await vi.advanceTimersByTimeAsync(PING.quiet)
  engine.check()
  engine.check()
  await flush()
  expect(pings()).toBe(2)
  pong(socket)
  await vi.advanceTimersByTimeAsync(PING.within)
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])

  // An act that asked first found it stale; its connection stood.
  await vi.advanceTimersByTimeAsync(PING.quiet)
  const act = expect(
    engine.command("agents.send", { text: "hi" }, "project")
  ).rejects.toMatchObject({ may_have_run: false })
  await vi.advanceTimersByTimeAsync(PING.within)
  await act
  expect([engine.stale, engine.status.state]).toEqual([true, "open"])
  engine.check()
  await flush()
  expect(engine.status.state).toBe("lost")
  engine.close()
})

test("checked, a large answer that was cut off once is not cut off again", async () => {
  const { engine } = await shownAgain()
  await vi.advanceTimersByTimeAsync(PING.quiet)
  const read = engine.call("projects.list", {})
  await flush()
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within + 250)
  const second = Socket.made[1]
  second.welcome()
  await vi.advanceTimersByTimeAsync(PING.quiet)
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within)
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])
  const asked = second.sent.find(({ method }) => method === "projects.list")!
  second.say({ type: "result", id: asked.id, ok: [] })
  await expect(read).resolves.toEqual([])
  engine.close()
})

test("checked, a connection with an act on its way is left to its pings, but one stale is let go whatever was cut off before", async () => {
  const { engine } = await shownAgain()
  const read = engine.call("projects.list", {}).catch(() => undefined)
  await vi.advanceTimersByTimeAsync(PING.quiet - 1)
  const act = expect(
    engine.command("agents.send", { text: "hi" }, "project")
  ).rejects.toMatchObject({ may_have_run: true })
  await vi.advanceTimersByTimeAsync(PING.quiet)
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within)
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])
  // Its pings find it silent, and it is let go; the next dies too.
  await vi.advanceTimersByTimeAsync(PING.every * 3)
  await act
  const second = Socket.made[1]
  second.close = () => {}
  second.welcome()
  await vi.advanceTimersByTimeAsync(PING.every * 3)
  expect([engine.stale, engine.status.state]).toEqual([true, "open"])
  engine.check()
  await vi.advanceTimersByTimeAsync(250)
  expect(Socket.made).toHaveLength(3)
  engine.close()
  await read
})

test("checked, a dial that hangs begins again once it is 5 s old, stale until heard, and a younger one is left; a road that moved begins it again at any age", async () => {
  const engine = new Engine(address, { ping: PING })
  await flush()
  await vi.advanceTimersByTimeAsync(PING.quiet - 1)
  engine.check()
  await flush()
  expect(Socket.made).toHaveLength(1)
  await vi.advanceTimersByTimeAsync(1)
  expect(engine.stale).toBe(false)
  engine.check()
  await flush()
  expect(Socket.made).toHaveLength(2)
  expect(engine.stale).toBe(true)
  engine.check()
  await flush()
  expect(Socket.made).toHaveLength(2)
  engine.anew()
  await flush()
  expect(Socket.made).toHaveLength(3)
  // The last one is the connection, whatever the others say.
  Socket.made[1].welcome()
  expect(engine.status.state).toBe("connecting")
  Socket.made[2].welcome()
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])
  engine.close()
})

test("checked again after a sleep, the connection made in place of a dead one is asked too, before its pings turn", async () => {
  const { engine } = await shownAgain()
  await vi.advanceTimersByTimeAsync(PING.quiet)
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within + 250)
  const second = Socket.made[1]
  second.close = () => {}
  second.welcome()
  pong(second)
  // Its pings sleep with the machine; the clock goes on.
  vi.setSystemTime(Date.now() + 600_000)
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within)
  expect([engine.stale, engine.status.state]).toEqual([true, "lost"])
  await vi.advanceTimersByTimeAsync(250)
  expect(Socket.made).toHaveLength(3)
  engine.close()
})

test("checked after a sleep, a large act that was answered holds a dead connection no more", async () => {
  const { engine, socket } = await shownAgain()
  const text = "a".repeat(200_000)
  const act = engine.command("agents.send", { text }, "project")
  await flush()
  const sent = socket.sent.find(({ method }) => method === "agents.send")!
  socket.say({ type: "result", id: sent.id, ok: null })
  await act
  vi.setSystemTime(Date.now() + 600_000)
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within)
  expect([engine.stale, engine.status.state]).toEqual([true, "lost"])
  engine.close()
})

test("checked after a sleep, an act on its way is left to the pings, as its answer may still come", async () => {
  const { engine, socket } = await shownAgain()
  const act = engine.command("agents.send", { text: "hi" }, "project")
  await flush()
  const sent = socket.sent.find(({ method }) => method === "agents.send")!
  vi.setSystemTime(Date.now() + 60_000)
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within * 2)
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])
  socket.say({ type: "result", id: sent.id, ok: null })
  await act
  engine.close()
})

test("checked, a commit on its way is left to the pings", async () => {
  const { engine, socket } = await shownAgain()
  const ended = vi.fn()
  engine.stream("project", "git.act", {} as never, () => {}, ended)
  await flush()
  expect(socket.sent.at(-1)).toMatchObject({ method: "git.act" })
  await vi.advanceTimersByTimeAsync(PING.quiet)
  engine.check()
  await vi.advanceTimersByTimeAsync(PING.within)
  expect([engine.stale, engine.status.state]).toEqual([false, "open"])
  expect(ended).not.toHaveBeenCalled()
  engine.close()
})

test("checked, an engine that still starts is left to its dial", async () => {
  const engine = new Engine(address, { ping: PING, staleOnLoss: true })
  await flush()
  await vi.advanceTimersByTimeAsync(PING.every)
  engine.check()
  await flush()
  expect([engine.stale, Socket.made.length]).toEqual([false, 1])
  engine.close()
})
