/**
 * The machines of `hosts.toml` as this machine's engine brings them by its
 * own ssh (`network.bring`, #3380). An update replaces the window at once,
 * and the engine as it next restarts, so a window may stand beside an
 * engine from before that method: there this device is held by that engine
 * where it can (`network.hold`), and by one child of main, `banda by-ssh`,
 * for the machines only ssh reaches: the same code, of the window's own
 * `banda`, which that engine restarts into. The window starts no ssh
 * itself. Once the engine is the new one, it brings them. What Settings
 * asks of a machine by ssh, and a port of one opened here, go the same
 * ways (`BySsh`). Once no supported Stable has the older engine, all but
 * that goes (#3787).
 */
import type { Answer, MethodOf, Params } from "@banda/contract"
import type {
  Bring,
  Held,
  Installing,
  OpenPort,
  PortHere,
  StoppedThere,
  StopThere,
  Tried,
  TrySsh,
} from "@banda/contract/network"
import { Refused } from "@banda/desktop-kit"
import {
  Cause,
  Data,
  Effect,
  FileSystem,
  Option,
  Queue,
  RcRef,
  Schema,
  Stream,
} from "effect"
import type { ChildProcessSpawner } from "effect/process"
import { command, lines } from "./child"

/** This machine's engine is from before the method asked of it, as it
 * says. */
export class Older extends Data.TaggedError("Older")<{
  readonly message: string
}> {}

/** What this machine's ssh does at the Person's gesture, but to bring a
 * machine (#3380): its engine starts it, or the child beside an older one.
 * Each fails with why, in the Person's words. */
export type BySsh = {
  /** Test: what is at an address, starting nothing there. */
  readonly test: (at: TrySsh) => Effect.Effect<Tried, Refused>
  /** Install at the address `ssh`: begun, and its lines so far each time
   * it says one, the last with how it ended. */
  readonly install: (ssh: string) => Stream.Stream<Installing, Refused>
  /** Ends the Install at `ssh`. */
  readonly cancelInstall: (ssh: string) => Effect.Effect<void, Refused>
  /** Stop Banda on the machine of a row. */
  readonly stop: (ask: StopThere) => Effect.Effect<StoppedThere, Refused>
  /** A port of a row's machine, open here while it is heard. */
  readonly open: (ask: OpenPort) => Stream.Stream<PortHere, Refused>
}

/** What main asks of a row of `hosts.toml`: its name, whether its engine
 * is started though it stopped there as asked, and what this window kept
 * of it from before its engine brought it. */
export type ToBring = Omit<Bring, "seed">

/** How long the door and the relay are asked before ssh beside them, as
 * the engine's own go has it (`OTHERS_FIRST` in by_row.rs). */
const OTHERS_FIRST = "3 seconds"

/** A line `banda by-ssh` prints: one thing said to the ask `id`, or that
 * it is over, refused or not. */
const Said = Schema.fromJsonString(
  Schema.Struct({
    id: Schema.Number,
    said: Schema.optional(Schema.Unknown),
    refused: Schema.optional(Schema.Struct({ message: Schema.String })),
    ended: Schema.optional(Schema.Boolean),
  })
)

/** A machine brought or held is away, for `why`. */
export const away = (why: string): Held => ({ reach: { state: "away", why } })
const isLive = (held: Held) => held.reach.state === "live"

const NETWORK = "network."
/** A method of the engine's `network`. */
export type OfNetwork = `${typeof NETWORK}${string}`

/** The one `banda by-ssh` of main: started with the first thing asked of
 * it, and ended as none is heard. What it keeps meanwhile is in a folder
 * made for it, which goes after it. It is asked a method of `network`, by
 * its name there, and says what the engine's own would, which main takes so
 * too. */
export const childBySsh = (
  banda: Effect.Effect<string, never, ChildProcessSpawner.ChildProcessSpawner>,
  env: Record<string, string>
) =>
  Effect.gen(function* () {
    const one = yield* RcRef.make({
      acquire: Effect.gen(function* () {
        const files = yield* FileSystem.FileSystem
        const kept = yield* files.makeTempDirectoryScoped({
          prefix: "banda-by-ssh-",
        })
        const child = yield* Effect.flatMap(banda, (program) =>
          command(program, ["by-ssh", kept], env)
        )
        const asks = yield* Queue.unbounded<string>()
        const hears = new Map<
          number,
          Queue.Queue<unknown, Refused | Cause.Done>
        >()
        yield* Effect.forkScoped(
          Stream.fromQueue(asks).pipe(
            Stream.encodeText,
            Stream.run(child.stdin),
            Effect.ignore
          )
        )
        const says = (line: string) =>
          Effect.map(
            Schema.decodeUnknownEffect(Said)(line),
            ({ id, refused, ended, said }) => {
              const queue = hears.get(id)
              if (queue === undefined) return
              if (refused)
                Queue.failCauseUnsafe(queue, Cause.fail(new Refused(refused)))
              else if (ended) Queue.endUnsafe(queue)
              else Queue.offerUnsafe(queue, said)
            }
          ).pipe(Effect.ignore)
        yield* Effect.forkScoped(
          lines(child).pipe(
            Stream.runForEach(says),
            Effect.ignore,
            // It ended: what it was asked is over.
            Effect.andThen(
              Effect.sync(() => {
                for (const queue of hears.values()) Queue.endUnsafe(queue)
              })
            )
          )
        )
        return { asks, hears, next: { id: 0 } }
      }),
    })
    return (method: OfNetwork, params: object) =>
      Stream.callback<unknown, Refused>((queue) =>
        Effect.gen(function* () {
          const { asks, hears, next } = yield* RcRef.get(one)
          const id = ++next.id
          const say = (ask?: object) =>
            Queue.offerUnsafe(asks, `${JSON.stringify({ id, ...ask })}\n`)
          yield* Effect.acquireRelease(
            Effect.sync(() => {
              hears.set(id, queue)
              say({ method: method.slice(NETWORK.length), params })
            }),
            () =>
              Effect.sync(() => {
                hears.delete(id)
                say()
              })
          )
        }).pipe(
          Effect.catch((error: { message: string }) =>
            Effect.sync(() => {
              const message = `ssh did not start: ${error.message}`
              Queue.failCauseUnsafe(queue, Cause.fail(new Refused({ message })))
            })
          )
        )
      )
  })

/** What the engine answers, or says until it ends it; or why it would
 * not. */
export type Asks = {
  readonly asks: <K extends "call" | "command", M extends MethodOf<K>>(
    kind: K,
    method: M,
    params: Params<M>
  ) => Effect.Effect<Answer<M>, Older | Refused>
  readonly hears: <M extends MethodOf<"stream">>(
    method: M,
    params: Params<M>
  ) => Stream.Stream<Answer<M>, Older | Refused>
}

/** What the Person asks of this machine's ssh, of the engine; or, where
 * that is older than the method, of the `child`, which says what that
 * engine's next run would (until #3787). */
export const bySshOf = (
  { asks, hears }: Asks,
  child: (method: OfNetwork, params: object) => Stream.Stream<unknown, Refused>
): BySsh => {
  const once = <
    K extends "call" | "command",
    M extends MethodOf<K> & OfNetwork,
  >(
    kind: K,
    method: M,
    params: Params<M> & object,
    /** The machine it is asked of, as the Person reads it. */
    machine: string
  ): Effect.Effect<Answer<M>, Refused> =>
    Effect.catchTag(asks(kind, method, params), "Older", () =>
      Stream.runHead(child(method, params)).pipe(
        Effect.flatMap(
          Option.match({
            onNone: () =>
              Effect.fail(
                new Refused({
                  message: `The connection to ${machine} ended meanwhile. Try again.`,
                })
              ),
            onSome: (said) => Effect.succeed(said as Answer<M>),
          })
        )
      )
    )
  return {
    test: (at) => once("call", "network.try_ssh", at, at.ssh),
    install: (ssh) =>
      Stream.fromEffect(asks("command", "network.install", { ssh })).pipe(
        // One that restarted knows of no Install there: as it ended.
        Stream.flatMap(() =>
          Stream.catchTag(
            hears("network.installing", { ssh }),
            "Refused",
            () => Stream.empty
          )
        ),
        // The child says it to the ask that begins it.
        Stream.catchTag(
          "Older",
          () =>
            child("network.install", { ssh }) as Stream.Stream<
              Installing,
              Refused
            >
        )
      ),
    cancelInstall: (ssh) =>
      Effect.asVoid(once("command", "network.cancel_install", { ssh }, ssh)),
    stop: (ask) => once("command", "network.stop_there", ask, ask.name),
    open: (ask) =>
      Stream.catchTag(
        hears("network.open_port", ask),
        "Older",
        () =>
          child("network.open_port", ask) as Stream.Stream<PortHere, Refused>
      ),
  }
}

/** A hold's words `said`: refused, it is away in those words, and ends. */
export const orAway = <E>(said: Stream.Stream<Held, E | Refused>) =>
  Stream.catchIf(
    said,
    (error): error is Refused => error instanceof Refused,
    ({ message }) => Stream.make(away(message))
  )

/** What brought a machine beside an older engine ended. */
class Over extends Data.TaggedError("Over") {}

/** Where this device is at the machine of `was`, beside an engine from
 * before `network.bring`: as that engine holds it (`hold`), and while
 * that is not live, after its door and relay had their time, as
 * `brought` brings it by ssh, until that ends. With `start` it starts an
 * engine stopped there as asked, until it was live: one stopped after
 * that stays so. */
export const besideOlder = (
  { was, start = false }: Pick<ToBring, "was" | "start">,
  hold: (hostKey: string) => Stream.Stream<Held>,
  brought: (start: boolean) => Stream.Stream<Held>
): Stream.Stream<Held> => {
  if (was === undefined) return brought(start)
  let starts = start
  return hold(was.host_key).pipe(
    Stream.changesWith((a, b) => !isLive(a) && !isLive(b)),
    Stream.switchMap((held) =>
      isLive(held)
        ? Stream.make<Held[]>({ ...held, host_key: was.host_key })
        : Stream.make<Held[]>({ reach: { state: "connecting" } }).pipe(
            Stream.concat(
              Stream.drain(Stream.fromEffect(Effect.sleep(OTHERS_FIRST)))
            ),
            Stream.concat(Stream.suspend(() => brought(starts))),
            Stream.concat(Stream.fail(new Over()))
          )
    ),
    Stream.tap((held) =>
      Effect.sync(() => {
        if (isLive(held)) starts = false
      })
    ),
    Stream.catchTag("Over", () => Stream.empty)
  )
}

/** What this machine's engine says, or where it is from before the method
 * `older`, until that engine's next boot (`boots` says each): the one it
 * restarts into is asked itself. */
export const beside =
  (older: Stream.Stream<Held>, boots: Stream.Stream<string>) =>
  (engine: Stream.Stream<Held, Older>): Stream.Stream<Held> =>
    Stream.catch(engine, () =>
      Stream.interruptWhen(older, Stream.runHead(Stream.drop(boots, 1)))
    )
