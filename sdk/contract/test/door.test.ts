/**
 * The client at an engine's door (ADR 0124, decision 3), without an
 * engine: a scripted socket stands in for the door, with a host key of
 * its own, so a test can make it lie exactly where it wants to.
 */
import { afterEach, beforeEach, expect, onTestFinished, test, vi } from "vitest"
import {
  askMessage,
  base64url,
  challengeMessage,
  goodbyeMessage,
  helloMessage,
  helloTo,
  signed,
  welcomeMessage,
  type Hello,
} from "../src/door"
import { PROTOCOL_RANGE } from "../src/generated/PROTOCOL_RANGE"
import type { Refusal } from "../src/generated/Refusal"
import {
  askAtDoor,
  type Asking,
  type Brings,
  type DoorKey,
  Engine,
  PROTOCOL,
  runsOn,
  type Status,
  Unreachable,
} from "../src/index"
import { here } from "../src/runs"

type Frame = { [key: string]: unknown }

/** A WebSocket the test drives: it records what the client sends. */
class Socket {
  static made: Socket[] = []
  sent: Frame[] = []
  closed = false
  onopen: (() => void) | null = null
  onmessage: ((message: { data: unknown }) => void) | null = null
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
    this.closed = true
    this.onclose?.()
  }
  say(frame: Frame) {
    this.onmessage?.({ data: JSON.stringify(frame) })
  }
}

type Pair = { publicKey: string; sign: (message: string) => Promise<string> }

/** An Ed25519 key pair: its public half as base64url, and what signs. */
async function pair(): Promise<Pair> {
  const made = (await crypto.subtle.generateKey("Ed25519", true, [
    "sign",
    "verify",
  ])) as CryptoKeyPair
  const raw = await crypto.subtle.exportKey("raw", made.publicKey)
  return {
    publicKey: base64url(new Uint8Array(raw)),
    sign: async (message) =>
      base64url(
        new Uint8Array(
          await crypto.subtle.sign(
            "Ed25519",
            made.privateKey,
            new TextEncoder().encode(message)
          )
        )
      ),
  }
}

const DEVICE = "0196f000-0000-7000-8000-0000000000d1"
const PROTOCOLS = { min: PROTOCOL, max: PROTOCOL }
const NONCE = "the-doors-nonce"

/** The door of a machine whose host key is `host`: its challenge, and
 * its welcome to the `hello` the client said. */
function doorOf(host: Pair) {
  return {
    challenge: async (signer = host, protocol = PROTOCOLS): Promise<Frame> => ({
      type: "challenge",
      nonce: NONCE,
      host_key: host.publicKey,
      time: 1_794_000_000_000,
      protocol,
      sig: await signer.sign(
        challengeMessage(NONCE, host.publicKey, 1_794_000_000_000, protocol)
      ),
    }),
    welcome: async (hello: Frame, signer = host): Promise<Frame> => ({
      type: "welcome",
      protocol: PROTOCOL,
      engine: "test",
      modules: ["agents"],
      door: {
        host_key: host.publicKey,
        device: DEVICE,
        sig: await signer.sign(welcomeMessage(String(hello.nonce), DEVICE)),
      },
    }),
  }
}

let host: Pair
let device: Pair
let key: DoorKey

beforeEach(async () => {
  Socket.made = []
  vi.stubGlobal("WebSocket", Socket)
  host = await pair()
  device = await pair()
  key = { device: DEVICE, hostKey: host.publicKey, sign: device.sign }
})

afterEach(() => vi.unstubAllGlobals())

/** The client of `key`'s device, and the socket it opened. */
async function knocking(options?: ConstructorParameters<typeof Engine>[1]) {
  const engine = new Engine(
    async () => ({ url: "ws://door", door: key }),
    options
  )
  const seen: Status[] = []
  engine.watch((status) => seen.push(status))
  await vi.waitFor(() => expect(Socket.made).toHaveLength(1))
  return { engine, socket: Socket.made[0]!, seen }
}

test("a device answers the door's challenge by its key, says what it follows with its hello, and is open once the host proved its own", async () => {
  const { engine, socket, seen } = await knocking()
  const events: unknown[] = []
  engine.follow(
    "project",
    7,
    {},
    (event) => events.push(event),
    () => {}
  )
  // The door speaks first: nothing goes before its challenge.
  socket.onopen?.()
  expect(socket.sent).toEqual([])

  const door = doorOf(host)
  socket.say(await door.challenge())
  await vi.waitFor(() => expect(socket.sent).toHaveLength(2))
  const [hello, subscribe] = socket.sent as [Frame, Frame]
  // The client says every protocol it speaks; the door picks one.
  expect(hello).toMatchObject({
    type: "hello",
    protocol: PROTOCOL_RANGE,
    device: DEVICE,
  })
  // Its key signed the door's nonce, that host key, no page's origin
  // here, and a nonce of its own.
  const said = helloMessage(NONCE, host.publicKey, "", String(hello.nonce))
  expect(await signed(device.publicKey, said, String(hello.sig))).toBe(true)
  // What it follows went with the hello, before any welcome.
  expect(subscribe).toMatchObject({ type: "subscribe", after: 7 })
  expect(engine.status.state).toBe("connecting")

  socket.say(await door.welcome(hello))
  await vi.waitFor(() => expect(engine.status.state).toBe("open"))
  socket.say({
    type: "event",
    subscription: subscribe.id,
    event: { seq: 8, kind: "x" },
  })
  await vi.waitFor(() => expect(events).toHaveLength(1))
  expect(seen.map((status) => status.state)).toEqual(["connecting", "open"])
  engine.close()
})

test("a door whose host key is another, or that did not sign its challenge, gets no hello", async () => {
  const other = await pair()
  for (const challenge of [
    // Another machine's door, however well it signs.
    () => doorOf(other).challenge(),
    // This machine's key named, by one who does not hold it.
    () => doorOf(host).challenge(other),
  ]) {
    Socket.made = []
    const { engine, socket } = await knocking()
    socket.say(await challenge())
    await vi.waitFor(() => expect(engine.status.state).toBe("refused"))
    expect(engine.status).toMatchObject({ refusal: { code: "forbidden" } })
    expect(socket.sent).toEqual([])
    expect(socket.closed).toBe(true)
    engine.close()
  }
})

test("a welcome that does not prove the host key over this client's nonce opens nothing, and nothing said before it counts", async () => {
  const { engine, socket } = await knocking()
  const events: unknown[] = []
  engine.follow(
    "project",
    0,
    {},
    (event) => events.push(event),
    () => {}
  )
  const door = doorOf(host)
  socket.say(await door.challenge())
  await vi.waitFor(() => expect(socket.sent).toHaveLength(2))
  const [hello, subscribe] = socket.sent as [Frame, Frame]
  // A pipe that repeats what it heard on another connection: an event,
  // and a welcome signed over another nonce.
  socket.say({
    type: "event",
    subscription: subscribe.id,
    event: { seq: 1, kind: "x" },
  })
  socket.say(await door.welcome({ ...hello, nonce: "another-nonce" }))
  await vi.waitFor(() => expect(engine.status.state).toBe("refused"))
  expect(events).toEqual([])
  expect(socket.closed).toBe(true)
  engine.close()
})

test("a device the machine removed is told so by the door, in the door's words, and nothing said after a goodbye opens a session", async () => {
  const { engine, socket } = await knocking()
  const events: unknown[] = []
  engine.follow(
    "project",
    0,
    {},
    (event) => events.push(event),
    () => {}
  )
  const door = doorOf(host)
  socket.say(await door.challenge())
  await vi.waitFor(() => expect(socket.sent).toHaveLength(2))
  const [, subscribe] = socket.sent as [Frame, Frame]
  const reason = {
    code: "revoked",
    message: "This device was removed from this machine. Pair it again.",
  }
  // A real socket closes a moment after it is asked to: what a pipe
  // says meanwhile, a welcome nobody signed and an event, counts for
  // nothing.
  const close = socket.close.bind(socket)
  socket.close = () => {}
  // Nobody signed this goodbye: it ends the connection, and is not the
  // machine's word.
  socket.say({ type: "goodbye", reason })
  socket.say({ type: "welcome", engine: "a pipe", modules: [] })
  socket.say({
    type: "event",
    subscription: subscribe.id,
    event: { seq: 1, kind: "x" },
  })
  await vi.waitFor(() => expect(engine.status.state).toBe("refused"))
  await new Promise((done) => setTimeout(done, 20))
  expect(engine.status).toEqual({ state: "refused", refusal: reason })
  expect(events).toEqual([])
  close()
  expect(engine.status.state).toBe("refused")
  engine.close()
})

test("a goodbye the host key signed to this client's own hello is the machine's own word, to that hello and in its session", async () => {
  const reason = {
    code: "revoked",
    message: "This device was removed from this machine. Pair it again.",
  }
  const goodbye = async (hello: Frame, signer = host): Promise<Frame> => ({
    type: "goodbye",
    reason,
    sig: await signer.sign(
      goodbyeMessage(NONCE, "", hello as Hello, reason as Refusal)
    ),
  })
  const door = doorOf(host)

  // To its hello. The door closes right after it says so: the close is
  // taken after the goodbye is weighed, not as a lost connection.
  const first = await knocking()
  first.socket.say(await door.challenge())
  await vi.waitFor(() => expect(first.socket.sent).toHaveLength(1))
  first.socket.say(await goodbye(first.socket.sent[0]!))
  first.socket.onclose?.()
  await vi.waitFor(() => expect(first.engine.status.state).toBe("refused"))
  expect(first.engine.status).toEqual({
    state: "refused",
    refusal: reason,
    signed: true,
  })
  first.engine.close()

  // In a session it had open; one another key signed is not.
  for (const [signer, signedSo] of [
    [host, true],
    [device, false],
  ] as const) {
    Socket.made = []
    const { engine, socket } = await knocking()
    socket.say(await door.challenge())
    await vi.waitFor(() => expect(socket.sent).toHaveLength(1))
    const hello = socket.sent[0]!
    socket.say(await door.welcome(hello))
    await vi.waitFor(() => expect(engine.status.state).toBe("open"))
    socket.say(await goodbye(hello, signer))
    socket.onclose?.()
    await vi.waitFor(() => expect(engine.status.state).toBe("refused"))
    expect(engine.status).toEqual({
      state: "refused",
      refusal: reason,
      ...(signedSo && { signed: true }),
    })
    engine.close()
  }

  // Signed to another hello, as one a pipe changed on its way: not this
  // client's, so not the machine's word to it.
  Socket.made = []
  const last = await knocking()
  last.socket.say(await door.challenge())
  await vi.waitFor(() => expect(last.socket.sent).toHaveLength(1))
  last.socket.say(await goodbye({ ...last.socket.sent[0]!, sig: "changed" }))
  await vi.waitFor(() => expect(last.engine.status.state).toBe("refused"))
  expect(last.engine.status).toEqual({ state: "refused", refusal: reason })
  last.engine.close()
})

test("a device that cannot sign now is not refused: the connection is lost, and tried again", async () => {
  key = { ...key, sign: () => Promise.reject(new Error("main is gone")) }
  const { engine, socket } = await knocking()
  socket.say(await doorOf(host).challenge())
  await vi.waitFor(() => expect(engine.status.state).toBe("lost"))
  expect(socket.sent).toEqual([])
  expect(socket.closed).toBe(true)
  engine.close()
})

test("a door that is busy before its challenge refuses nothing: the connection is lost, and tried again", async () => {
  const { engine, socket } = await knocking()
  const busy: Refusal = { code: "busy", message: "Try again in a moment." }
  socket.say({ type: "goodbye", reason: busy })
  await vi.waitFor(() => expect(engine.status.state).toBe("lost"))
  expect(socket.sent).toEqual([])
  engine.close()
})

test("at a door, the window asks strictly, and a role goes to no engine without members: it says which Banda to update (ADR 0183, decision 9)", async () => {
  const { engine, socket } = await knocking()
  socket.onopen?.()
  const door = doorOf(host)
  socket.say(await door.challenge())
  await vi.waitFor(() => expect(socket.sent).toHaveLength(1))
  const hello = socket.sent[0]!
  expect(hello).toMatchObject({ type: "hello", strict: true })
  socket.say({
    ...(await door.welcome(hello)),
    named: { name: "arc", icon: "server" },
    version: "0.2554.0",
  })
  await vi.waitFor(() => expect(engine.status.state).toBe("open"))

  // An invitation with no role goes as it is.
  // Closed before it is answered, it is lost.
  engine.command("network.invite", {}).catch(() => undefined)
  await vi.waitFor(() => expect(socket.sent).toHaveLength(2))
  expect(socket.sent[1]).toMatchObject({ method: "network.invite" })

  // With one, the engine is asked first whether it has members: one from
  // before them refuses that `invalid`, and the invitation never goes.
  const invited = engine.command("network.invite", {
    role: "viewer",
    name: "Ann",
  })
  await vi.waitFor(() => expect(socket.sent).toHaveLength(3))
  const asked = socket.sent[2]!
  expect(asked).toMatchObject({ method: "members.list" })
  socket.say({
    type: "result",
    id: asked.id,
    error: {
      code: "invalid",
      message: 'There is no method "members.list".',
      unknown: "members.list",
    },
  })
  await expect(invited).rejects.toMatchObject({
    refusal: {
      code: "invalid",
      message:
        "Banda on arc is 0.2554.0, which cannot let another Person in: update Banda on arc.",
    },
  })
  expect(socket.sent).toHaveLength(3)
  engine.close()
})

/** The door's `socket` lets `engine` in. */
async function letIn(engine: Engine, socket: Socket) {
  socket.onopen?.()
  const door = doorOf(host)
  socket.say(await door.challenge())
  await vi.waitFor(() => expect(socket.sent).toHaveLength(1))
  socket.say(await door.welcome(socket.sent[0]!))
  await vi.waitFor(() => expect(engine.status.state).toBe("open"))
}

test("an invitation whose engine goes silent as it is asked what it has fails then, unsent, and never goes later by itself", async () => {
  const { engine, socket } = await knocking({
    unreachable: () => new Unreachable("arc", "arc is away"),
    ping: { every: 50, quiet: 60_000, within: 60_000 },
  })
  await letIn(engine, socket)
  const invited = engine.command("network.invite", {
    role: "viewer",
    name: "Ann",
  })
  await expect(invited).rejects.toMatchObject({
    name: "Unreachable",
    may_have_run: false,
  })
  expect(engine.stale).toBe(true)
  const methods = socket.sent.flatMap(({ method }) => method ?? [])
  expect(methods).toEqual(["members.list"])
  engine.close()
})

test("an invitation whose connection breaks as the engine is asked what it has goes again on the next", async () => {
  const { engine, socket } = await knocking({
    unreachable: () => new Unreachable("arc", "arc is away"),
  })
  const opened = async (at: Socket) => {
    await letIn(engine, at)
    await vi.waitFor(() =>
      expect(at.sent.at(-1)).toMatchObject({ method: "members.list" })
    )
    return at.sent.at(-1)!
  }
  const invited = engine.command("network.invite", {
    role: "viewer",
    name: "Ann",
  })
  await opened(socket)
  socket.close()
  await vi.waitFor(() => expect(Socket.made).toHaveLength(2))
  const next = Socket.made[1]!
  next.say({ type: "result", id: (await opened(next)).id, ok: [] })
  await vi.waitFor(() =>
    expect(next.sent.at(-1)).toMatchObject({ method: "network.invite" })
  )
  next.say({ type: "result", id: next.sent.at(-1)!.id, ok: { id: "i" } })
  await expect(invited).resolves.toEqual({ id: "i" })
  engine.close()
})

test("a client with no page takes its socket, its checks, its random bytes, its origin and its version from where it runs, and no WebSocket of a browser's (P4-13)", async () => {
  // As the phone's frame: no browser's WebSocket in scope, and its own.
  vi.stubGlobal("WebSocket", undefined)
  const page = here()
  const verify = vi.fn(page.verify)
  const hmac = vi.fn(page.hmac)
  const random = vi.fn(page.random)
  const back = runsOn({
    socket: (url) => new Socket(url),
    verify,
    hmac,
    random,
    origin: () => "app://phone",
    version: () => "0.9999.0",
  })
  try {
    const { engine, socket } = await knocking()
    const door = doorOf(host)
    socket.say(await door.challenge())
    await vi.waitFor(() => expect(socket.sent).toHaveLength(1))
    const [hello] = socket.sent as [Frame]
    // The host's signature was checked by what it runs on, and the hello
    // names its version and signs its origin, with a nonce of its own.
    expect(verify).toHaveBeenCalled()
    expect(random).toHaveBeenCalledWith(32)
    expect(hello).toMatchObject({ type: "hello", version: "0.9999.0" })
    const said = helloMessage(
      NONCE,
      host.publicKey,
      "app://phone",
      String(hello.nonce)
    )
    expect(await signed(device.publicKey, said, String(hello.sig))).toBe(true)
    engine.close()

    // An ask with an invitation proves it by the HMAC it runs on.
    const secret = base64url(new Uint8Array(32).fill(7))
    const asker = { key: device.publicKey, sign: device.sign }
    const stop = askAtDoor(
      "ws://door",
      { ...asker, name: "Pixel", kind: "phone" },
      () => {},
      { hostKey: host.publicKey, secret }
    )
    const asking = Socket.made.at(-1)!
    asking.say(await door.challenge())
    await vi.waitFor(() => expect(asking.sent).toHaveLength(1))
    const [ask] = asking.sent as [Frame]
    expect(hmac).toHaveBeenCalledOnce()
    expect(ask).toMatchObject({ type: "ask", invited: expect.any(String) })
    const asked = askMessage(
      NONCE,
      host.publicKey,
      "app://phone",
      device.publicKey,
      "phone",
      "Pixel"
    )
    expect(await signed(device.publicKey, asked, String(ask.sig))).toBe(true)
    stop()
  } finally {
    back()
  }
})

test("an invitation a client cannot prove where it runs is refused as no invitation, not lost (P4-13)", async () => {
  const back = runsOn({
    hmac: () => Promise.reject(new Error("no HMAC here")),
  })
  try {
    const heard: unknown[] = []
    const secret = base64url(new Uint8Array(32).fill(7))
    const asker = { key: device.publicKey, sign: device.sign }
    askAtDoor(
      "ws://door",
      { ...asker, name: "Pixel", kind: "phone" },
      (asking) => heard.push(asking),
      { hostKey: host.publicKey, secret }
    )
    const asking = Socket.made.at(-1)!
    asking.say(await doorOf(host).challenge())
    await vi.waitFor(() => expect(heard).toHaveLength(1))
    expect(heard[0]).toMatchObject({ state: "refused" })
    expect(asking.sent).toEqual([])
  } finally {
    back()
  }
})

/** A device asks by an invitation at a door that speaks up to `door`,
 * from a client that speaks up to `ours`, with `brings` where it has a
 * machine of its own: the socket it asks on and what it heard. */
async function invitedTo(door: number, ours: number, brings?: Brings) {
  const spoken = { ...PROTOCOL_RANGE }
  Object.assign(PROTOCOL_RANGE, { max: ours })
  onTestFinished(() => void Object.assign(PROTOCOL_RANGE, spoken))
  const heard: Asking[] = []
  const secret = base64url(new Uint8Array(32).fill(7))
  const asker = { key: device.publicKey, sign: device.sign }
  askAtDoor(
    "ws://door",
    { ...asker, name: "Ann's laptop", kind: "desktop" },
    (asking) => heard.push(asking),
    { hostKey: host.publicKey, secret },
    brings
  )
  const socket = Socket.made.at(-1)!
  socket.say(await doorOf(host).challenge(host, { min: 1, max: door }))
  return { socket, heard }
}

const VOUCHED = { entries: [], by: "her-machine", sig: "its-word" }

test("a device brings its network by an invitation once its own machine vouched for this door's connection, and sends it only as the door asks for it (#2771)", async () => {
  const brings = vi.fn(async () => VOUCHED)
  const { socket, heard } = await invitedTo(4, 4, brings)
  await vi.waitFor(() => expect(socket.sent).toHaveLength(1))
  expect(brings).toHaveBeenCalledExactlyOnceWith({
    nonce: NONCE,
    host_key: host.publicKey,
  })
  expect(socket.sent[0]).toMatchObject({ type: "ask", network: true })

  // A door that takes none, as by an invitation for the Person's own
  // device, is sent none.
  const asked = { type: "asked", code: "AAAA-BBBB", until: 1 }
  socket.say(asked)
  await vi.waitFor(() => expect(heard).toHaveLength(1))
  expect(socket.sent).toHaveLength(1)

  // One that asks is sent it, once.
  socket.say({ ...asked, network: true })
  socket.say({ ...asked, network: true })
  await vi.waitFor(() => expect(heard).toHaveLength(3))
  expect(socket.sent.slice(1)).toEqual([{ type: "network", brought: VOUCHED }])
})

test("a device that cannot bring its network asks nothing, so its invitation is as it was: at an older door, refused by its own machine, or with no answer in time (#2771)", async () => {
  const brings = vi.fn(async () => VOUCHED)
  const older = await invitedTo(3, 4, brings)
  await vi.waitFor(() => expect(older.heard).toHaveLength(1))
  expect(older.heard).toEqual([{ state: "kept", why: "older" }])
  expect(brings).not.toHaveBeenCalled()

  const error = new Error("not of this network")
  const refused = await invitedTo(4, 4, () => Promise.reject(error))
  await vi.waitFor(() => expect(refused.heard).toHaveLength(1))
  expect(refused.heard).toEqual([{ state: "kept", why: "unvouched", error }])

  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  onTestFinished(() => void vi.useRealTimers())
  const waits = vi.fn(() => new Promise<never>(() => {}))
  const silent = await invitedTo(4, 4, waits)
  while (waits.mock.calls.length === 0)
    await new Promise((done) => setImmediate(done))
  await vi.advanceTimersByTimeAsync(5_000)
  expect(silent.heard).toMatchObject([{ state: "kept", why: "unvouched" }])

  for (const { socket } of [older, refused, silent]) {
    expect(socket.sent).toEqual([])
    expect(socket.closed).toBe(true)
  }
})

test("a device with no machine of its own, and a client that speaks no protocol a door takes a network from, ask as ever (#2771)", async () => {
  const brings = vi.fn(async () => VOUCHED)
  for (const [door, ours, own] of [
    [4, 4, undefined],
    [3, 4, undefined],
    [4, 3, brings],
    [3, 3, brings],
  ] as const) {
    const { socket } = await invitedTo(door, ours, own)
    await vi.waitFor(() => expect(socket.sent).toHaveLength(1))
    expect(socket.sent[0]).toMatchObject({ type: "ask" })
    expect(socket.sent[0]).not.toHaveProperty("network")
  }
  expect(brings).not.toHaveBeenCalled()
})

test("till this client speaks that protocol, a window asks by a link as one with nothing to bring does: the same frame, the same word heard, and its own machine asked nothing (#2771)", async () => {
  const brings = vi.fn(async () => VOUCHED)
  const asked = { type: "asked", code: "AAAA-BBBB", until: 1, network: true }
  // At a door that takes a network too.
  for (const door of [3, 4]) {
    const went = []
    for (const own of [undefined, brings]) {
      const { socket, heard } = await invitedTo(door, 3, own)
      await vi.waitFor(() => expect(socket.sent).toHaveLength(1))
      socket.say(asked)
      await vi.waitFor(() => expect(heard).toHaveLength(1))
      went.push({ sent: socket.sent, heard })
    }
    expect(went[1]).toEqual(went[0])
    expect(went[0]).toMatchObject({ heard: [{ state: "asked" }] })
  }
  expect(brings).not.toHaveBeenCalled()
})

test("a hello is the door's hello to one host key from one origin, and nothing more (helloTo)", () => {
  const hello = (hostKey: string, origin: string) =>
    `banda-door/hello/1\ndoor-nonce\n${hostKey}\n${origin}\nmine`
  const own = "app://banda"
  expect(helloTo(hello("H0ST", own), "H0ST", own)).toBe(true)
  // Another machine's door, another origin or none, another message, or
  // one with more to it: none.
  const not = [
    hello("0THER", own),
    hello("H0ST", "https://elsewhere.example"),
    hello("H0ST", ""),
    "banda-door/welcome/1\nmine\ndevice",
    "banda-door/ask/1\na\nb\nc\nd\nphone\ne",
    `${hello("H0ST", own)}\nmore`,
    "pay Bob",
  ]
  for (const message of not)
    expect(helloTo(message, "H0ST", own), message).toBe(false)
})
