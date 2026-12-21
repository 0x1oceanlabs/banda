/**
 * The engine, as the window reaches it: `banda start --with-parent`, run
 * on the window's `banda` (program.ts), a packed Banda's own copy (ADR
 * 0086). The engine is the session's service, which outlives the window:
 * a systemd unit on Linux, a launchd job on macOS. That program starts it
 * when it does not run, prints where it listens, and follows it while the
 * window is open; the window's end, or the app's crash, leaves the engine
 * running (decisions 1 and 3). Where the engine is the window's child, as
 * for Banda Local, on Windows for now, and where systemd or launchd did
 * not start it, that program is the engine, `serve --with-parent` (ADR
 * 0020), and stops with the window (child.ts); on macOS the app stays as
 * its window closes (closing.ts).
 *
 * The window learns the engine's address from the first line, and forgets
 * it while the engine is down. An engine Quit Banda stopped, here or by
 * `banda stop`, ends the program with code 0: the window quits then
 * (`stopped`). One stopped as asked by anything else, as its unit stopped
 * by hand, ends it with code 3: the window stays, its Panes say Banda is
 * stopped on this machine, and it starts the engine again when the Person
 * says (`start`; ADR 0124, decision 9). One that crashed is started
 * again. Quit Banda here runs `banda stop --force` (`Stop`).
 *
 * The page reaches the engine at its door, as the device this window is
 * (ADR 0124, decision 5). Main is this machine's console, as whoever
 * reads `engine.json` is, so it pairs the window with no question: each
 * time the engine starts, by this device's key (key.ts), which makes no
 * second record, and pairs anew after a lost key or a lost device store.
 * The page gets the door's address, the device and the host key, never
 * the owner secret, and main signs its `hello` to that door alone. The
 * page served for development pairs so too, by a key of its own, as a
 * device of its own origin (`WindowKey`, #3577). A pairing that fails
 * is tried again, and said in the log and, after one try, to the page.
 * Main's own client, and what it relays, stay on the loopback API. It
 * starts with `path` as its PATH, when there is one: on macOS, the login
 * shell's (login.ts), and with `env` over the window's environment: the
 * Node the app provides for the adapters it carries (ADR 0059).
 */
import {
  type Address,
  type Answer,
  type Code,
  Engine as Client,
  helloTo,
  lacks,
  type MethodOf,
  type Params,
  type Refusal,
  Refused as EngineRefused,
} from "@banda/contract"
import type { Held, Machine, PairedDevice } from "@banda/contract/network"
import {
  type EngineAt,
  HERE,
  type HostState,
  type NotLetIn,
  sameData,
  STOPPED_HERE,
} from "@banda/core"
import { Engine, Refused as Refusing } from "@banda/desktop-kit"
import {
  Cause,
  Console,
  Context,
  Data,
  Deferred,
  Effect,
  FiberHandle,
  Layer,
  Option,
  Queue,
  Schedule,
  Schema,
  Stream,
  SubscriptionRef,
} from "effect"
import { ChildProcess, ChildProcessSpawner } from "effect/process"
import {
  away,
  beside,
  besideOlder,
  bySshOf,
  type BySsh,
  childBySsh,
  Older,
  orAway,
  type ToBring,
} from "./by-ssh"
import { command, keepRunning, known, lines } from "./child"
import { type WindowKey } from "./key"
import { Program } from "./program"

/** The first line `start --with-parent` prints; `window` is where the
 * window listens for `banda menu`. */
const Running = Schema.fromJsonString(
  Schema.Struct({
    protocol: Schema.Number,
    port: Schema.Number,
    secret: Schema.String,
    window: Schema.String,
    // Its door, and the host key it proves there: none from an engine
    // older than the door, which the page is not joined to.
    door: Schema.optional(Schema.Number),
    host_key: Schema.optional(Schema.String),
  })
)

/** What the page is told to do while main tries to pair it again. */
const TRIES_AGAIN =
  "It tries again; if this stays, quit Banda and open it again."

/** How long one try at pairing may take. */
const PAIRS_WITHIN = "10 seconds"

/** How soon a pairing that failed is tried again: sooner at first, and
 * every 30 s at most. */
const PAIRED_AGAIN = Schedule.min([
  Schedule.exponential("2 seconds"),
  Schedule.spaced("30 seconds"),
])

/**
 * Pairs this window with the engine `client` reaches, by `key`: its
 * device there, the same one each time. It goes by the machine's name,
 * as `banda devices add --self` names it. An engine that refused main's
 * client pairs nothing, and says so at once; given up on (`given`), it
 * watches no more.
 */
async function paired(
  client: Client,
  key: WindowKey,
  given: AbortSignal
): Promise<string> {
  await new Promise<void>((opened, refused) => {
    const stop = client.watch((status) => {
      if (status.state === "open") opened()
      else if (status.state === "refused")
        refused(new Error(status.refusal.message))
      else return
      queueMicrotask(() => stop())
    })
    given.addEventListener("abort", () => stop(), { once: true })
  })
  const { status } = client
  const name = (status.state === "open" && status.named?.name) || "This machine"
  const device = await client.command("network.add", {
    key: key.public,
    kind: "desktop",
    ...(key.dev
      ? // The page served for development: a device of its own origin,
        // not this machine's own window, so it has an arrangement of its
        // own (ADR 0127, decision 3; #3577); a device of the network, as
        // any, named for where it runs, as Settings → Devices shows it.
        // It is this machine's own window too, and pairs itself again
        // once removed, as that one does (#4646).
        {
          name: `Development page on ${name}`,
          here: false,
          origin: key.origin,
          again: true,
        }
      : { name, here: true }),
  })
  return device.id
}

/** The code `start --with-parent` ends with once the engine stopped as
 * asked, but not by Quit Banda (`engine/src/control.rs`). */
const STOPPED = 3

/** The engine was stopped as asked, but not by Quit Banda (ADR 0124,
 * decision 9). Its message is what the page says of it. */
export class EngineStopped extends Data.TaggedError("EngineStopped")<{
  readonly message: string
}> {}

/** How the page's words begin while Banda here has not let this window
 * in at its door (P1-12). */
const NOT_JOINED_HERE = "Banda on this machine has not let this window in"

/** This window was not let in at its own engine's door, in the words
 * the page shows (P1-12), and why, for its card (#3591). */
export class NotJoined extends Data.TaggedError("NotJoined")<{
  readonly message: string
  readonly notLetIn: NotLetIn
}> {}

/** Why a try at pairing failed, by what failed it (#3591): a key
 * paired already as another device is refused as a conflict. */
export const notLetInBy = (error: unknown): NotLetIn => ({
  cause:
    error instanceof EngineRefused && error.refusal.code === "conflict"
      ? "taken"
      : "other",
  said: error instanceof Error ? error.message : String(error),
})

/** This machine's engine as the page's own connection reaches it, beside
 * what main and its modules read of it (`Engine`). */
export class OwnEngine extends Context.Service<
  OwnEngine,
  {
    /** Where the engine listens, as `Engine.address` says it, once this
     * window is paired there; but it says why not while the engine is
     * stopped, or once a try at pairing failed, so the page's Panes say
     * so and nothing waits longer than that try. */
    readonly reached: Effect.Effect<EngineAt, EngineStopped | NotJoined>
    /** Where it is reached once this window is paired there, which it
     * waits for; but why not while the engine is stopped. */
    readonly joined: Effect.Effect<EngineAt, EngineStopped>
    /** This machine's engine as the page is told it with the other
     * machines, with no name (#3583), now and as it changes: starting
     * (connecting), live, stopped, or refused, in the words of why it
     * has not let this window in. Not guessed by the page from its
     * connection. */
    readonly here: Effect.Effect<HostState>
    readonly heres: Stream.Stream<HostState>
    /** Starts an engine that was stopped; running, it changes nothing. */
    readonly start: Effect.Effect<void>
    /** Pairs this window with the running engine anew, as at its start,
     * and gives the page where it reaches it once that is done, which it
     * does not wait for: its session ended as
     * revoked, as after this machine joined a network, which knows this
     * window's key by another id and as another machine's device (ADR
     * 0164). A window removed, here or on another machine, is paired
     * again too: its own machine never shuts it out, and that pairing
     * counts here alone (ADR 0164, decisions 5 and 7, as amended
     * 2026-12-12). */
    readonly pair: Effect.Effect<void>
    /** This device's signature of the page's `hello` to this engine's
     * door; anything else is refused. */
    readonly sign: (message: string) => Effect.Effect<string, Unexpected>
    /** The port of this machine's loopback that this engine carries to
     * the door of the machine of `hostKey`, dialled through `relay` by
     * this device's key (`network.dial`; ADR 0177, decision 4); the
     * relay's refusal of this device, in words for the Person; or none,
     * said in the log, where it has no key or the engine would not. The
     * key's seed goes to this engine alone, and from here alone. With
     * `team`, the device this window is at a team's machine and its name:
     * this engine carries the Person's Quiet there (#2867). With `pass`,
     * the secret of the invitation this device is not paired by yet: the
     * engine dials by the pass key it makes, which that machine names to
     * its relay while the invitation is open (#4960). */
    readonly dial: (
      hostKey: string,
      relay: string,
      by?: DialBy
    ) => Effect.Effect<DialAnswer | undefined>
    /** Where this engine brings this window's device at the machine of a
     * row of `hosts.toml`, while it is heard, as that changes
     * (`network.bring`; #3380): by its door or relay, else by ssh, which
     * this engine starts and the window never does. Beside an engine from
     * before that method, `banda by-ssh` does (by-ssh.ts). It ends with
     * the engine's run. */
    readonly bring: (ask: ToBring) => Stream.Stream<Held>
    /** Whether this engine has that method: one from before this window,
     * until it restarts into the update, makes no machine `banda by-ssh`
     * brings one network with this one, so none is added by then. */
    readonly brings: Effect.Effect<boolean>
    /** What this engine's ssh does at the Person's gesture, but to bring a
     * machine: Test, Install and Stop Banda, and a port of one opened here
     * (by-ssh.ts). */
    readonly bySsh: BySsh
    /** Where this engine holds this window's device at the machine of
     * `hostKey`, while it is heard, as that changes (`network.hold`;
     * #3045): by this device's key, whose seed goes to this engine alone,
     * as a dial's. The engine's refusal is its last word; it ends with
     * none where it has no key, or as the engine stops. */
    readonly hold: (hostKey: string) => Stream.Stream<Held>
    /** Goes to the machine of `hostKey` again now, as the Person asks,
     * past a refusal or a wait there (`network.dial` with `retry` and no
     * relay): a hold there follows. What goes wrong is said in the log. */
    readonly again: (hostKey: string) => Effect.Effect<void>
    /** Hands this window's device `machine` on this engine
     * (`network.hand`; ADR 0164, decision 8), which reaches and holds it
     * so; refused where the window is not paired here, or the network
     * removed that machine for good. */
    readonly hand: (machine: Machine) => Effect.Effect<void, Refusing>
    /** Lets this window's device go of the machine of `hostKey` on this
     * engine (`network.unhand`), as the Person removes it. */
    readonly unhand: (hostKey: string) => Effect.Effect<void, Refusing>
  }
>()("banda/OwnEngine") {}

/** The device this window is on its own machine, once it is paired
 * there (`joined`); refused where its engine stopped. */
export const deviceOf = (joined: OwnEngine["Service"]["joined"]) =>
  Effect.gen(function* () {
    const at = yield* Effect.mapError(
      joined,
      (stopped) => new Refusing(stopped)
    )
    return at.door.device
  })

/** What else a dial by host key goes by: the team's device this window
 * is at that machine, or an invitation's pass (`network.dial`). */
export type DialBy = Pick<Params<"network.dial">, "team" | "pass">

/** What a dial by host key answers: the engine's, with its port, or the
 * relay's refusal of this device. */
export type DialAnswer = { port: number } | { refused: string }

/** The engine's first line was not what `start --with-parent` prints. */
class Unexpected extends Data.TaggedError("Unexpected")<{
  readonly message: string
}> {}

/** Each boot of the engine, as main's client `client` opens on it: what
 * follows a stream the engine may end hears it again from the next. */
export const bootsOf = (client: Client) =>
  Stream.callback<string>((queue) =>
    Effect.acquireRelease(
      Effect.sync(() =>
        client.watch((status) => {
          if (status.state === "open") Queue.offerUnsafe(queue, status.boot)
        })
      ),
      (stop) => Effect.sync(stop)
    )
  ).pipe(Stream.changes)

/** The engine's layer: see `Engine` (@banda/desktop-kit) and `OwnEngine`.
 * `stopped` is called once Quit Banda stopped the engine. With `key`,
 * this device's, the page reaches the engine at its door. */
export const engineLayer = (
  path: Effect.Effect<
    Option.Option<string>,
    never,
    ChildProcessSpawner.ChildProcessSpawner
  > = Effect.succeed(Option.none()),
  env: Record<string, string> = {},
  stopped: () => void = () => {},
  key?: WindowKey
) =>
  Layer.effectContext(
    Effect.gen(function* () {
      const program = yield* Program
      const variables = Option.match(yield* path, {
        onNone: () => env,
        onSome: (PATH) => ({ ...env, PATH }),
      })
      const address = yield* SubscriptionRef.make(Option.none<Address>())
      // Where the page reaches it, once the window is paired there.
      const forPage = yield* SubscriptionRef.make(
        Option.none<EngineAt | NotJoined>()
      )
      // The pairing of the running engine, one at a time.
      const pairing = yield* FiberHandle.make()
      // A retry can get a different ID. Keep the last one for the log
      // alone, never for a new session.
      let lastDevice: string | undefined
      const pairingHere = () =>
        `banda: pairing window machine=local device=${lastDevice ?? "unknown"}`
      /** Say every failed attempt in the log. Only a new reason changes
       * what the page shows. */
      const notPaired = (
        { cause, said, code }: NotLetIn & { code?: Code },
        then = TRIES_AGAIN
      ) => {
        const message = `${NOT_JOINED_HERE}: ${said.replace(/\.?$/, ".")} ${then}`
        return Effect.gen(function* () {
          yield* Console.error(
            `${pairingHere()} failed code=${code ?? cause} words=${JSON.stringify(said.slice(0, 512))}`
          )
          const was = yield* SubscriptionRef.get(forPage)
          if (
            Option.exists(
              was,
              (at) => at instanceof NotJoined && at.message === message
            )
          )
            return
          yield* SubscriptionRef.set(
            forPage,
            Option.some(new NotJoined({ message, notLetIn: { cause, said } }))
          )
        })
      }
      // The host key the running engine proves at its door.
      let hostKey: string | undefined
      // What the running engine said as it started, which the page's
      // address is made from.
      let run: typeof Running.Type | undefined
      let client: Client | undefined
      const door = yield* Deferred.make<string>()
      // Whether it was stopped, not by Quit Banda, until it is started.
      const down = yield* SubscriptionRef.make(false)
      const at = known(address).pipe(
        Stream.runHead,
        Effect.map(Option.getOrThrow)
      )
      /** Main's one client, on the loopback API. */
      const clientNow = () =>
        (client ??= new Client(() => Effect.runPromise(at)))
      /**
       * What the page is given for a run that said its door: the door,
       * once this window is paired there, tried again until it is; never
       * the owner secret, to any page (#3577).
       */
      const forThePage = (said: typeof Running.Type) => {
        // Only a test's window has none: main always gives one.
        if (!key)
          return notPaired({
            cause: "other",
            said: "this window has no key of its own",
          })
        const { door: port, host_key: proves } = said
        if (port === undefined || proves === undefined)
          return notPaired(
            { cause: "older", said: "its engine is older than this window" },
            "Quit Banda and open it again."
          )
        hostKey = proves
        return Effect.gen(function* () {
          yield* Console.info(`${pairingHere()} attempt`)
          const here = clientNow()
          return yield* Effect.tryPromise({
            try: (given) => paired(here, key, given),
            catch: (error) => {
              const status = here.status
              const refusal =
                error instanceof EngineRefused
                  ? error.refusal
                  : status.state === "refused"
                    ? status.refusal
                    : undefined
              return { ...notLetInBy(error), code: refusal?.code }
            },
          })
        }).pipe(
          Effect.timeoutOrElse({
            duration: PAIRS_WITHIN,
            orElse: () =>
              Effect.fail<NotLetIn>({
                cause: "silent",
                said: "its engine did not answer.",
              }),
          }),
          Effect.tapError((why) => notPaired(why)),
          // Its schedule never ends: the run's end interrupts it.
          Effect.retry({ schedule: PAIRED_AGAIN }),
          Effect.orDie,
          Effect.tap((device) => {
            lastDevice = device
            return Console.info(`${pairingHere()} paired`)
          }),
          Effect.flatMap((device) =>
            SubscriptionRef.set(
              forPage,
              Option.some<EngineAt>({
                url: `ws://127.0.0.1:${port}/ws`,
                door: { device, hostKey: proves },
              })
            )
          )
        )
      }
      /** The first line of a run: where it listens, and the door. */
      const started = (line: string) =>
        Schema.decodeUnknownEffect(Running)(line).pipe(
          Effect.mapError(
            (error) =>
              new Unexpected({
                message: `it said something unexpected: ${error.message}`,
              })
          ),
          Effect.flatMap((running) =>
            Effect.andThen(
              SubscriptionRef.set(
                address,
                Option.some({
                  url: `ws://127.0.0.1:${running.port}/ws`,
                  secret: running.secret,
                })
              ),
              Deferred.succeed(door, running.window)
            ).pipe(
              // Beside the run, which reads on; the run's end interrupts
              // it, before what the run said is forgotten.
              Effect.andThen(Effect.sync(() => (run = running))),
              Effect.andThen(FiberHandle.run(pairing, forThePage(running)))
            )
          )
        )
      const running = keepRunning(
        "engine",
        Effect.flatMap(program.path, (binary) =>
          command(binary, ["start", "--with-parent"], variables)
        ),
        (child) => {
          let first = true
          // Every line is read, so the pipe never fills; the address
          // is kept until the engine dies, then forgotten.
          return lines(child).pipe(
            Stream.runForEach((line) => {
              if (!first) return Effect.void
              first = false
              return started(line)
            }),
            Effect.andThen(Effect.never),
            Effect.scoped,
            Effect.ensuring(
              Effect.all([
                // First, so its pairing says nothing after.
                FiberHandle.clear(pairing),
                SubscriptionRef.set(address, Option.none()),
                SubscriptionRef.set(forPage, Option.none()),
              ]).pipe(
                Effect.andThen(
                  Effect.sync(() => {
                    hostKey = undefined
                    run = undefined
                  })
                )
              )
            )
          )
        },
        {
          // It stopped as asked: by Quit Banda, or by something else.
          last: (code) => code === 0 || code === STOPPED,
          // As long as `banda stop --force` gives it elsewhere (`Stop`):
          // on Windows Quit Banda stops it by its stdin.
          grace: "30 seconds",
        }
      )
      yield* Effect.forkScoped(
        Effect.gen(function* () {
          while (true) {
            // Quit Banda stopped it: Banda quits.
            if ((yield* running) !== STOPPED) return yield* Effect.sync(stopped)
            // Stopped otherwise, the window stays until the Person starts
            // it again.
            yield* SubscriptionRef.set(down, true)
            yield* SubscriptionRef.changes(down).pipe(
              Stream.filter((is) => !is),
              Stream.runHead
            )
          }
        })
      )
      // Stopped now, or while it waits: the page's connection hears why.
      const whenDown = SubscriptionRef.changes(down).pipe(
        Stream.filter((is) => is),
        Stream.runHead,
        Effect.andThen(
          Effect.fail(new EngineStopped({ message: STOPPED_HERE }))
        )
      )
      yield* Effect.addFinalizer(() => Effect.sync(() => client?.close()))
      const reached = Effect.raceFirst(
        known(forPage).pipe(
          Stream.runHead,
          Effect.map(Option.getOrThrow),
          Effect.flatMap((at) =>
            at instanceof NotJoined ? Effect.fail(at) : Effect.succeed(at)
          )
        ),
        whenDown
      )
      const joined = Effect.raceFirst(
        known(forPage).pipe(
          Stream.filter((at): at is EngineAt => !(at instanceof NotJoined)),
          Stream.runHead,
          Effect.map(Option.getOrThrow)
        ),
        whenDown
      )
      const hereOf = (
        stopped: boolean,
        at: Option.Option<EngineAt | NotJoined>
      ): HostState => {
        const none = { build: null, version: null }
        return stopped
          ? { name: HERE, state: "stopped" }
          : Option.match(at, {
              onNone: (): HostState => ({ name: HERE, state: "connecting" }),
              onSome: (at): HostState =>
                at instanceof NotJoined
                  ? {
                      name: HERE,
                      state: "refused",
                      why: at.message,
                      notLetIn: at.notLetIn,
                    }
                  : { name: HERE, state: "live", ...none, own: none },
            })
      }
      const here = Effect.zipWith(
        SubscriptionRef.get(down),
        SubscriptionRef.get(forPage),
        hereOf
      )
      const heres = Stream.zipLatestWith(
        SubscriptionRef.changes(down),
        SubscriptionRef.changes(forPage),
        hereOf
      ).pipe(Stream.changesWith((a: HostState, b: HostState) => sameData(a, b)))
      /** Asks `ask` of the engine as this window's device; refused with
       * `words` and the engine's. */
      const asDevice = <A>(
        words: string,
        ask: (device: string) => Promise<A>
      ) =>
        Effect.flatMap(deviceOf(joined), (device) =>
          Effect.tryPromise({
            try: () => ask(device),
            catch: (error) =>
              new Refusing({
                message: `${words}: ${error instanceof Error ? error.message : String(error)}`,
              }),
          })
        )
      /** Why the engine would not do `method`, or what broke on the way;
       * that it is older than the method where it says so. */
      const wouldNot = (method: string, refusal?: Refusal, error?: unknown) =>
        refusal && lacks(refusal, method)
          ? new Older({ message: refusal.message })
          : new Refusing({
              message:
                refusal?.message ??
                (error instanceof Error ? error.message : String(error)),
            })
      /** What the engine says to `method` until it ends it, or why it
       * would not. */
      const hears = <M extends MethodOf<"stream">>(
        method: M,
        params: Params<M>
      ): Stream.Stream<Answer<M>, Older | Refusing> =>
        Stream.callback((queue) =>
          Effect.acquireRelease(
            Effect.sync(() =>
              clientNow().stream(
                undefined,
                method,
                params,
                (said) => Queue.offerUnsafe(queue, said),
                (refusal, error) =>
                  refusal || error
                    ? Queue.failCauseUnsafe(
                        queue,
                        Cause.fail(wouldNot(method, refusal, error))
                      )
                    : Queue.endUnsafe(queue)
              )
            ),
            (stop) => Effect.sync(stop)
          )
        )
      /** What the engine answers `method`, or why it would not. */
      const asks = <K extends "call" | "command", M extends MethodOf<K>>(
        kind: K,
        method: M,
        params: Params<M>
      ) =>
        Effect.tryPromise({
          try: async () => {
            const client = clientNow()
            const given = params as never
            return (await (kind === "call"
              ? client.call(method as MethodOf<"call">, given)
              : client.command(
                  method as MethodOf<"command">,
                  given
                ))) as Answer<M>
          },
          catch: (error) =>
            wouldNot(
              method,
              error instanceof EngineRefused ? error.refusal : undefined,
              error
            ),
        })
      const hold = (hostKey: string): Stream.Stream<Held> =>
        key === undefined
          ? Stream.empty
          : Stream.catch(
              hears("network.hold", { host_key: hostKey, seed: key.seed }),
              ({ message }) => Stream.make(away(message))
            )
      const broughtBy = ({ seed }: { seed: string }, ask: ToBring) =>
        hears("network.bring", { ...ask, seed }).pipe(orAway)
      const child = yield* childBySsh(program.path, variables)
      const bySsh = bySshOf({ asks, hears }, child)
      const own = {
        reached,
        joined,
        here,
        heres,
        // No longer stopped at once, so the address asked next waits.
        start: SubscriptionRef.set(down, false),
        pair: Effect.suspend(() => {
          const now = run
          if (!key || now === undefined) return Effect.void
          // As at the start: it says it is this machine's own window again,
          // as the network had it as another's or removed it; the page
          // served for development, its own device again.
          // Asked again from here on, not with the old device.
          return SubscriptionRef.set(forPage, Option.none()).pipe(
            Effect.andThen(FiberHandle.run(pairing, forThePage(now))),
            // A run that ended meanwhile has no pairing to go on with.
            Effect.andThen(
              Effect.suspend(() =>
                run === now ? Effect.void : FiberHandle.clear(pairing)
              )
            )
          )
        }),
        sign: (message: string) =>
          key && hostKey !== undefined && helloTo(message, hostKey, key.origin)
            ? Effect.succeed(key.sign(message))
            : Effect.fail(
                new Unexpected({
                  message:
                    "This device signs only its hello to this machine's door.",
                })
              ),
        dial: (hostKey: string, relay: string, by?: DialBy) =>
          key === undefined
            ? Effect.succeed(undefined)
            : Effect.tryPromise<DialAnswer, unknown>({
                try: async () => {
                  const ask = { host_key: hostKey, relay, seed: key.seed }
                  const { port } = await clientNow()
                    .call("network.dial", { ...ask, ...by })
                    .catch((error: unknown) => {
                      // An engine from before passes (#4960), until it
                      // restarts into its update, dials by this device's
                      // own key, as it did.
                      if (
                        error instanceof EngineRefused &&
                        lacks(error.refusal, "pass")
                      )
                        return clientNow().call("network.dial", {
                          ...ask,
                          team: by?.team,
                        })
                      throw error
                    })
                  // A dial through a relay answers its port, always.
                  if (port === undefined) throw new Error("it answered no port")
                  return { port }
                },
                catch: (error) => error,
              }).pipe(
                Effect.catch((error) =>
                  error instanceof EngineRefused &&
                  error.refusal.code === "forbidden"
                    ? Effect.succeed({ refused: error.message })
                    : Console.error(
                        `banda: this machine's engine did not dial by host key: ${error instanceof Error ? error.message : String(error)}`
                      ).pipe(Effect.as(undefined))
                )
              ),
        bring: (ask: ToBring): Stream.Stream<Held> => {
          if (key === undefined)
            return Stream.make<Held[]>({
              reach: {
                state: "refused",
                code: "forbidden",
                why: "this device has no key to pair with",
              },
            })
          const asked = broughtBy(key, ask).pipe(
            beside(
              Stream.suspend(() =>
                besideOlder(ask, hold, (start) =>
                  orAway(
                    child("network.bring", {
                      ...ask,
                      start,
                      seed: key.seed,
                    }) as Stream.Stream<Held, Refusing>
                  )
                )
              ),
              bootsOf(clientNow())
            )
          )
          // Once this window is paired here: no other has it brought.
          return Stream.unwrap(
            Effect.match(joined, {
              onSuccess: () => asked,
              onFailure: ({ message: why }) => Stream.make(away(why)),
            })
          )
        },
        // By the first word of a machine no row names, which starts nothing.
        brings:
          key === undefined
            ? Effect.succeed(true)
            : broughtBy(key, { name: "" }).pipe(
                Stream.runHead,
                Effect.match({ onFailure: () => false, onSuccess: () => true })
              ),
        bySsh,
        hold,
        again: (hostKey: string) =>
          key === undefined
            ? Effect.void
            : Effect.tryPromise(() =>
                clientNow().call("network.dial", {
                  host_key: hostKey,
                  seed: key.seed,
                  retry: true,
                })
              ).pipe(
                Effect.asVoid,
                Effect.catch((error) =>
                  Console.error(
                    `banda: this machine's engine did not go there again: ${error instanceof Error ? error.message : String(error)}`
                  )
                )
              ),
        hand: (machine: Machine) =>
          Effect.flatMap(
            asDevice(
              "This machine's engine did not keep it",
              (device): Promise<PairedDevice> =>
                clientNow().command("network.hand", {
                  device,
                  machines: [machine],
                })
            ),
            (kept) =>
              // One the network removed is handed to none.
              kept.machines?.some((one) => one.host_key === machine.host_key)
                ? Effect.void
                : Effect.fail(
                    new Refusing({
                      message:
                        "Your network removed this machine for good: it joins again only with a new host key.",
                      code: "revoked",
                    })
                  )
          ),
        unhand: (hostKey: string) =>
          asDevice("This machine's engine did not let it go", (device) =>
            clientNow().command("network.unhand", {
              device,
              host_key: hostKey,
            })
          ).pipe(Effect.asVoid),
      }
      return Context.make(Engine, {
        address: at,
        client: Effect.sync(clientNow),
        door: Deferred.await(door),
      }).pipe(Context.add(OwnEngine, own))
    })
  )

/** What `banda stop` prints as it refuses: the refusal's code, which a
 * caller acts on (`Refusal`). */
const Refused = Schema.fromJsonString(
  Schema.Struct({ error: Schema.Struct({ code: Schema.String }) })
)
/** The code `banda stop` refuses with while Agents work, with no terminal
 * to ask in. */
const WORKING: Code = "conflict"

/**
 * Quit Banda's stop of the engine (ADR 0086, decision 3): `banda stop
 * --force` on the window's `banda`, which stops the engine, its Agents,
 * Harnesses and Terminals, and returns once it has gone, or after half a
 * minute. The page asked first while Agents work; an update restarts the
 * engine with it, once no Thread works or the Person said so.
 * `unlessWorking` is `banda stop` with no terminal to ask in, as macOS's
 * Quit runs it (closing.ts): it stops the engine where no Agent works,
 * and refuses where some do, for the window to ask. On Windows, which has
 * no `banda stop` yet (ADR 0090, step 10), the engine is the window's
 * child, and stops as the window goes: its stdin closes, and it has half
 * a minute (child.ts).
 */
export class Stop extends Context.Service<
  Stop,
  {
    /** Whether the engine is gone after it: one that could not be
     * stopped still runs (#3591). */
    readonly engine: Effect.Effect<boolean>
    /** Whether Agents work, and it stopped nothing. Else it stopped the
     * engine, found none running, or could not stop it, as when it does
     * not run or takes over half a minute. */
    readonly unlessWorking: Effect.Effect<boolean>
  }
>()("banda/Stop") {
  static readonly layer = Layer.effect(Stop)(
    Effect.gen(function* () {
      const program = yield* Program
      const spawner = yield* ChildProcessSpawner.ChildProcessSpawner
      /** `banda stop` with `more`: its exit code, and what it printed; it
       * fails when it cannot run, or after half a minute. */
      const stop = (...more: string[]) =>
        Effect.scoped(
          Effect.gen(function* () {
            const binary = yield* program.path
            const child = yield* spawner.spawn(
              ChildProcess.make(binary, ["stop", ...more], {
                extendEnv: true,
                stdin: "ignore",
                stdout: "pipe",
                stderr: "inherit",
              })
            )
            return yield* Effect.all(
              [
                child.exitCode,
                child.stdout.pipe(Stream.decodeText, Stream.mkString),
              ],
              { concurrency: 2 }
            )
          })
        ).pipe(Effect.timeout("30 seconds"))
      const stopped =
        process.platform === "win32"
          ? Effect.succeed(true)
          : stop("--force").pipe(
              Effect.map(([code]) => code === 0),
              Effect.orElseSucceed(() => false)
            )
      return {
        engine: stopped,
        unlessWorking: stop().pipe(
          Effect.map(
            ([code, said]) =>
              code !== 0 &&
              Option.exists(
                Schema.decodeUnknownOption(Refused)(said.trim()),
                (refused) => refused.error.code === WORKING
              )
          ),
          Effect.orElseSucceed(() => false)
        ),
      }
    })
  )
}
