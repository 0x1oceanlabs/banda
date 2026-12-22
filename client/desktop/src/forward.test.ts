/**
 * Another machine's port opened here (ADR 0120, decision 2), with a fake
 * of `Hosts` that says which machines are live and one of this machine's
 * engine, which opens it: what that does with ssh is its own tests' to
 * say (engine/tests/door/ssh.rs).
 */
import { connect, createServer, type AddressInfo, type Server } from "node:net"
import { afterEach, expect, it } from "@effect/vitest"
import type { OpenPort, PortHere } from "@banda/contract/network"
import type { HostState } from "@banda/core"
import type { Refused } from "@banda/desktop-kit"
import { Effect, Layer, Queue, Stream, SubscriptionRef } from "effect"
import type { BySsh } from "./by-ssh"
import { OwnEngine } from "./engine"
import { Forwards, isPort } from "./forward"
import { Hosts } from "./hosts"

/** This machine's engine as it opens a port there: what it was asked, and
 * a server of the test's own at each port it gives, which answers each
 * connection "arc's"; or, while nothing listens there, ends each with no
 * byte, as ssh does. A port of `TAKEN` is taken here: the next one is
 * given, or none where it is asked for as the same. */
function fakeEngine() {
  const asks: OpenPort[] = []
  const taken = new Set<number>()
  let listens = true
  const open = (ask: OpenPort) =>
    Stream.callback<PortHere>((queue) =>
      Effect.gen(function* () {
        asks.push(ask)
        Queue.offerUnsafe(queue, { state: "opening" })
        if (ask.same && taken.has(ask.port)) {
          Queue.offerUnsafe(queue, { state: "taken" })
          return Queue.endUnsafe(queue)
        }
        yield* Effect.acquireRelease(
          Effect.callback<Server>((resume) => {
            const server = createServer((socket) => {
              socket.on("error", () => {})
              if (listens) socket.end("arc's")
              else socket.destroy()
            })
            const at = taken.has(ask.port) ? 0 : ask.port
            server.listen(at, "127.0.0.1", () => resume(Effect.succeed(server)))
          }),
          (server) => Effect.sync(() => server.close())
        ).pipe(
          Effect.tap((server) =>
            Effect.sync(() => {
              const { port } = server.address() as AddressInfo
              Queue.offerUnsafe(queue, { state: "open", port })
            })
          )
        )
      })
    )
  return {
    asks,
    taken,
    open,
    /** Whether a program listens on that machine's port. */
    listens: (yes: boolean) => void (listens = yes),
  }
}

const live = (name: string): HostState => ({
  name,
  ssh: name,
  state: "live",
  build: null,
  version: null,
  own: { build: null, version: null },
})

/** Main's hosts, which says only how each machine is. */
const hostsLayer = (states: SubscriptionRef.SubscriptionRef<HostState[]>) =>
  Layer.succeed(Hosts)({
    current: SubscriptionRef.get(states),
    changes: SubscriptionRef.changes(states),
    doors: Effect.succeed([]),
    address: () => Effect.die("unused"),
    addressNow: () => Effect.die("unused"),
    addressWhenBack: () => Effect.die("unused"),
    signed: () => Effect.die("unused"),
    woke: Effect.die("unused"),
    start: () => Effect.die("unused"),
    pair: () => Effect.die("unused"),
    add: () => Effect.die("unused"),
    set: () => Effect.die("unused"),
    remove: () => Effect.die("unused"),
    test: () => Effect.die("unused"),
    stop: () => Effect.die("unused"),
    suggestions: Effect.die("unused"),
    install: () => Effect.die("unused"),
    cancelInstall: () => Effect.die("unused"),
    door: () => Effect.die("unused"),
    asked: () => Effect.die("unused"),
    join: () => Effect.die("unused"),
    hand: () => Effect.die("unused"),
  })

const forwards = (
  states: SubscriptionRef.SubscriptionRef<HostState[]>,
  { open }: Pick<BySsh, "open">
) =>
  Forwards.layer.pipe(
    Layer.provide(hostsLayer(states)),
    Layer.provide(
      Layer.succeed(OwnEngine)({
        bySsh: { open },
      } as unknown as OwnEngine["Service"])
    )
  )

const servers: Server[] = []
afterEach(async () => {
  for (const server of servers.splice(0))
    await new Promise((done) => server.close(done))
})

/** A program of this device's that listens on a port of its own. */
const listening = () =>
  new Promise<number>((done) => {
    const server = createServer((socket) => {
      // What only asks whether the port is taken hangs up at once.
      socket.on("error", () => {})
      socket.end("this device's")
    })
    servers.push(server)
    server.listen(0, "127.0.0.1", () =>
      done((server.address() as AddressInfo).port)
    )
  })

/** A port nothing listens on here now. */
const free = async () => {
  const port = await listening()
  const server = servers.pop()!
  await new Promise((done) => server.close(done))
  return port
}

/** What answers on this device's `port`. */
const said = (port: number) =>
  Effect.promise(
    () =>
      new Promise<string>((done) => {
        let all = ""
        const socket = connect(port, "127.0.0.1")
        socket.on("data", (chunk) => (all += String(chunk)))
        socket.on("close", () => done(all || "nothing"))
        socket.on("error", () => done("nothing"))
      })
  )

it("a port is one from 1 to 65535", () => {
  expect([0, 1, 3000, 65_535, 65_536, 3.5].map(isPort)).toEqual([
    false,
    true,
    true,
    true,
    false,
    false,
  ])
})

it.live(
  "a live machine's port opens here at the same port, once for two clicks, and ends as the machine goes away",
  () =>
    Effect.gen(function* () {
      const fake = fakeEngine()
      const states = yield* SubscriptionRef.make([live("arc")])
      const port = yield* Effect.promise(free)
      yield* Effect.gen(function* () {
        const { open } = yield* Forwards
        expect(yield* open("arc", port)).toBe(port)
        expect(yield* said(port)).toBe("arc's")
        // A second click asks for no second forward.
        expect(yield* open("arc", port)).toBe(port)
        expect(fake.asks).toHaveLength(1)
        expect(fake.asks[0]).toEqual({ name: "arc", port, same: false })

        // arc goes away: its forward ends with its link.
        yield* SubscriptionRef.set(states, [
          { name: "arc", ssh: "arc", state: "away", why: "asleep" },
        ])
        while ((yield* said(port)) !== "nothing") yield* Effect.sleep(20)
        // Nothing waits: a click says so at once.
        expect(yield* open("arc", port)).toBe("away")
        expect(fake.asks).toHaveLength(1)
      }).pipe(Effect.provide(forwards(states, fake)))
    })
)

it.live("a machine reached through its relay alone opens no port here", () =>
  Effect.gen(function* () {
    const fake = fakeEngine()
    const states = yield* SubscriptionRef.make<HostState[]>([
      { ...live("away"), ssh: undefined, relayAlone: true },
    ])
    yield* Effect.gen(function* () {
      const { open } = yield* Forwards
      const refused = yield* Effect.flip(open("away", 8080))
      expect(refused.message).toBe(
        "away is reached through its relay, which opens no port of it here."
      )
    }).pipe(Effect.provide(forwards(states, fake)))
  })
)

it.live(
  "a port nothing listens on there is silent, its forward kept, and opens once a program does; a sign-in's port is not heard first",
  () =>
    Effect.gen(function* () {
      const fake = fakeEngine()
      fake.listens(false)
      const states = yield* SubscriptionRef.make([live("arc")])
      const port = yield* Effect.promise(free)
      const other = yield* Effect.promise(free)
      yield* Effect.gen(function* () {
        const { open } = yield* Forwards
        expect(yield* open("arc", port)).toBe("silent")
        expect(yield* open("arc", port)).toBe("silent")
        expect(yield* open("arc", other, true)).toBe(other)
        fake.listens(true)
        expect(yield* open("arc", port)).toBe(port)
        expect(fake.asks).toHaveLength(2)
      }).pipe(Effect.provide(forwards(states, fake)))
    })
)

it.live(
  "a port this device has for another opens at another, unless it is asked for as the same alone, which is taken",
  () =>
    Effect.gen(function* () {
      const fake = fakeEngine()
      const states = yield* SubscriptionRef.make([live("arc")])
      const port = yield* Effect.promise(free)
      const held = yield* Effect.promise(free)
      fake.taken.add(held)
      yield* Effect.gen(function* () {
        const { open } = yield* Forwards
        // A sign-in's page names the port: another one is no use.
        expect(yield* open("arc", held, true)).toBe("taken")
        expect(yield* open("arc", port, true)).toBe(port)
        const moved = yield* open("arc", held)
        expect(moved).not.toBe(held)
        expect(yield* said(moved as number)).toBe("arc's")
        // A forward of it at another port is no answer either, and is not
        // asked for again.
        expect(yield* open("arc", held, true)).toBe("taken")
        expect(fake.asks).toHaveLength(3)
      }).pipe(Effect.provide(forwards(states, fake)))
    })
)

it.live(
  "a port the engine did not open says why, or away where the machine went meanwhile",
  () =>
    Effect.gen(function* () {
      const states = yield* SubscriptionRef.make([live("arc")])
      const why = "No port from 3000 on is free here."
      const refuses = Stream.make<PortHere[]>({ state: "refused", why })
      const ends = Stream.empty
      const goes = Stream.fromEffectDrain(
        SubscriptionRef.set(states, [
          { name: "arc", ssh: "arc", state: "away", why: "asleep" },
        ])
      )
      const opens = (answer: Stream.Stream<PortHere, Refused>) =>
        Forwards.use(({ open }) => open("arc", 3000)).pipe(
          Effect.provide(forwards(states, { open: () => answer }))
        )
      expect((yield* Effect.flip(opens(refuses))).message).toBe(why)
      expect((yield* Effect.flip(opens(ends))).message).toBe(
        "ssh to arc did not open its port 3000."
      )
      expect(yield* opens(goes)).toBe("away")
    })
)

it.live(
  "a machine this window does not reach, and what is no port, are refused",
  () =>
    Effect.gen(function* () {
      const fake = fakeEngine()
      const states = yield* SubscriptionRef.make([live("arc")])
      yield* Effect.gen(function* () {
        const { open } = yield* Forwards
        const none = yield* open("mini", 3000).pipe(Effect.flip)
        expect(none.message).toBe("This window reaches no machine mini.")
        const no = yield* open("arc", 70_000).pipe(Effect.flip)
        expect(no.message).toBe("70000 is no port.")
      }).pipe(Effect.provide(forwards(states, fake)))
    })
)
