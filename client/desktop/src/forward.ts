/**
 * A port of another machine, opened on this device (ADR 0120, decision 2):
 * the capability `forward_port`. A click on a link to arc's own computer,
 * as `localhost:3000` in an arc reply, asks for it: this machine's engine
 * runs one more ssh to arc, from this device's loopback to arc's
 * (`network.open_port`, #3380).
 *
 * The same port here when it is free, so a page that names its own
 * address, a dev server's socket and a sign-in's callback work unchanged;
 * else the next free one. It lasts while the window runs and that machine
 * is live, and ends with its link; a later click opens it again. Nothing
 * waits: for a machine away it says so at once (ADR 0106, law 4).
 *
 * Only the Person's click asks. It listens on loopback only.
 */
import { createConnection } from "node:net"
import { join } from "node:path"
import type { PortHere } from "@banda/contract/network"
import type { HostState } from "@banda/core"
import { Refused } from "@banda/desktop-kit"
import {
  Console,
  Context,
  Deferred,
  Effect,
  Layer,
  Schema,
  Semaphore,
  Stream,
} from "effect"
import { OwnEngine } from "./engine"
import { handedLayer } from "./handed"
import { Hosts } from "./hosts"
import type { DeviceKey } from "./key"

/** How long a forward's port here has to say that nothing listens
 * there, in ms: ssh's answer from that machine, one way there and back. */
const HEARD = 300

/** Whether a forward's `port` here reaches a program there: where none
 * listens on that machine's port, ssh takes the connection here and ends
 * it at once, with no byte. One that says something, or stays open for
 * `HEARD`, as a server that waits to be asked does, has one. */
const answersOn = (port: number) =>
  Effect.callback<boolean>((resume) => {
    const socket = createConnection({ host: "127.0.0.1", port })
    let said = false
    const say = (yes: boolean) => () => {
      if (said) return
      said = true
      clearTimeout(waited)
      socket.destroy()
      resume(Effect.succeed(yes))
    }
    const waited = setTimeout(say(true), HEARD)
    socket.once("data", say(true))
    socket.once("close", say(false))
    socket.once("error", say(false))
    return Effect.sync(() => {
      clearTimeout(waited)
      socket.destroy()
    })
  })

/** Whether `port` is one a machine listens on. */
export const isPort = (port: number) =>
  Number.isInteger(port) && port >= 1 && port <= 65_535

/** Whether `machine` is live in `hosts`, at the same `ssh`. */
const liveIn = (hosts: readonly HostState[], machine: HostState) =>
  hosts.some(
    (one) =>
      one.name === machine.name &&
      one.ssh === machine.ssh &&
      one.state === "live"
  )

/** A forward of `port` that listens at `have`, as one asked for with
 * `same` takes it: `taken` where it listens at another port. */
const asked = (have: number, port: number, same: boolean) =>
  same && have !== port ? ("taken" as const) : have

/** Other machines' ports, opened here (the module's words). */
export class Forwards extends Context.Service<
  Forwards,
  {
    /**
     * Opens port `port` of host `machine`, by its key in `hosts.toml`, on
     * this device's loopback: the port it listens on here, the same when
     * that was free, or the one a forward of it already has. `away` while
     * that machine is not live, at once. With `same`, only at the same
     * port, which a page that answers to it names, as a sign-in's does,
     * and for a sign-in's time: `taken` where this device has it for
     * another. Without it, `silent` where nothing listens on that port
     * there: the forward stays, for the next ask. Fails, saying why,
     * for a machine this window does not reach, what is no port, or no
     * free port here.
     */
    readonly open: (
      machine: string,
      port: number,
      same?: boolean
    ) => Effect.Effect<number | "away" | "taken" | "silent", Refused>
  }
>()("banda/Forwards") {
  static readonly layer = Layer.effect(Forwards)(
    Effect.gen(function* () {
      const hosts = yield* Hosts
      const { bySsh } = yield* OwnEngine
      const scope = yield* Effect.scope
      /** A lock for each port of a machine that was asked for. */
      const locks = new Map<string, Semaphore.Semaphore>()
      /** The port here of each forward that listens, by its machine and
       * that machine's port. */
      const kept = new Map<string, number>()

      /** Has `machine`'s `port` open here until it ends there or the
       * machine is no longer live: `ready` hears where, or why not. */
      const run = (
        machine: HostState,
        port: number,
        same: boolean,
        ready: Deferred.Deferred<number | "taken", Refused>
      ) =>
        Effect.gen(function* () {
          const { name } = machine
          const key = `${name}:${port}`
          const gone = hosts.changes.pipe(
            Stream.filter((now) => !liveIn(now, machine)),
            Stream.runHead
          )
          const says = (now: PortHere) =>
            Effect.gen(function* () {
              if (now.state === "refused")
                return yield* new Refused({ message: now.why })
              if (now.state === "taken")
                return yield* Deferred.succeed(ready, now.state)
              if (now.state !== "open") return
              kept.set(key, now.port)
              yield* Console.error(
                `banda: ${name}'s port ${port} is open here as ${now.port}`
              )
              yield* Deferred.succeed(ready, now.port)
            })
          yield* bySsh
            .open({ name, port, same })
            .pipe(
              Stream.runForEach(says),
              Effect.raceFirst(gone),
              Effect.ensuring(Effect.sync(() => kept.delete(key)))
            )
          yield* Console.error(`banda: ${name}'s port ${port} is closed here`)
          // Ended with no word of it.
          yield* Deferred.fail(
            ready,
            new Refused({
              message: `ssh to ${name} did not open its port ${port}.`,
            })
          )
        }).pipe(Effect.catch((refused) => Deferred.fail(ready, refused)))

      /** The machine `machine` as it is now, live: `away` where it is
       * not, and a refusal for one this window does not reach. */
      const liveNow = (machine: string) =>
        Effect.gen(function* () {
          const now = yield* hosts.current
          const host = now.find((one) => one.name === machine)
          if (!host)
            return yield* new Refused({
              message: `This window reaches no machine ${machine}.`,
            })
          return host.state === "live" ? host : ("away" as const)
        })

      /** A new forward to `host`'s `port`. */
      const start = (host: HostState, port: number, same: boolean) =>
        Effect.gen(function* () {
          // One that listens since this open began to wait.
          const have = kept.get(`${host.name}:${port}`)
          if (have !== undefined) return asked(have, port, same)
          // A port is carried by ssh, which a machine joined at its
          // door has none of (ADR 0152, decision 2).
          if (host.ssh === undefined)
            return yield* new Refused({
              message: host.relayAlone
                ? `${host.name} is reached through its relay, which opens no port of it here.`
                : `${host.name} is reached at its door alone: add its ssh address in Settings → Machines to open its ports here.`,
            })
          const ready = yield* Deferred.make<number | "taken", Refused>()
          yield* Effect.forkIn(run(host, port, same, ready), scope)
          return yield* Effect.catch(Deferred.await(ready), (refused) =>
            Effect.flatMap(liveNow(host.name), (now) =>
              now === "away" ? Effect.succeed(now) : Effect.fail(refused)
            )
          )
        })

      // What needs no ssh is answered at once, and never behind another
      // open: a forward that listens, a machine away, what is refused.
      const reach = (machine: string, port: number, same: boolean) =>
        Effect.gen(function* () {
          if (!isPort(port))
            return yield* new Refused({ message: `${port} is no port.` })
          const have = kept.get(`${machine}:${port}`)
          if (have !== undefined) return asked(have, port, same)
          const host = yield* liveNow(machine)
          if (host === "away") return host
          // One at a time, so a port there is opened here once.
          const key = `${machine}:${port}`
          const lock = locks.get(key) ?? Semaphore.makeUnsafe(1)
          locks.set(key, lock)
          return yield* lock.withPermit(start(host, port, same))
        })
      // A sign-in's port is listened on there only once its page is
      // asked, so it is not heard first.
      const open = (machine: string, port: number, same = false) =>
        Effect.gen(function* () {
          const here = yield* reach(machine, port, same)
          if (same || typeof here !== "number") return here
          return (yield* answersOn(here)) ? here : ("silent" as const)
        })

      return { open }
    })
  )
}

/**
 * The other machines of `hosts.toml` in the config folder `config`, and
 * their ports opened here: what main's root builds of both. `key` is this
 * device's, by which it pairs at their doors; the host keys they proved
 * and the names those handed were given are kept in Banda's `state`
 * (`Hosts.layer`). They are built over
 * `under`, which has this machine's engine: the machines it says the
 * device was handed are reached beside the file's (handed.ts).
 */
export const reaching =
  (config: string, key?: DeviceKey, state?: string) =>
  <A, E, R>(under: Layer.Layer<A, E, R>) =>
    handedLayer.pipe(
      Layer.provideMerge(
        Forwards.layer.pipe(
          Layer.provideMerge(
            Hosts.layer(join(config, "hosts.toml"), {
              key,
              proved: state && join(state, "host-keys.json"),
              names: state && join(state, "host-names.json"),
            })
          )
        )
      ),
      Layer.provideMerge(under)
    )

/** The bridge's `sign`, answered beside its code: this device's
 * signature of the page's `hello` to this machine's door, or to that of
 * another machine it is paired at; anything else is refused. */
export const signedHello = (message: string) =>
  OwnEngine.use((engine) => engine.sign(message)).pipe(
    Effect.catch((refused) =>
      Hosts.use((hosts) => hosts.signed(message)).pipe(
        Effect.flatMap((signed) =>
          signed === undefined ? Effect.fail(refused) : Effect.succeed(signed)
        )
      )
    )
  )

/** The bridge's `hostForward`, answered beside its code (ADR 0089,
 * decision 9): the page's click asks `Forwards.open`. */
export const forwardAnswer = [
  Schema.Tuple([Schema.String, Schema.Number, Schema.Boolean]),
  ([name, port, same]: readonly [string, number, boolean]) =>
    Forwards.use((forwards) => forwards.open(name, port, same)),
] as const
