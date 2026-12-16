/**
 * The machines of `hosts.toml` as this machine's engine brings them by its
 * own ssh (`network.bring`, #3380). An update replaces the window at once,
 * and the engine as it next restarts, so a window may stand beside an
 * engine from before that method: there this device is held by that engine
 * where it can (`network.hold`), and by one child of main, `banda by-ssh`,
 * for the machines only ssh reaches: the same code, of the window's own
 * `banda`, which that engine restarts into. The window starts no ssh
 * itself. Once the engine is the new one, it brings them.
 */
import type { Bring, Held } from "@banda/contract/network"
import {
  type Cause,
  Data,
  Effect,
  FileSystem,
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

/** What main asks of a row of `hosts.toml`: its name, whether its engine
 * is started though it stopped there as asked, and what this window kept
 * of it from before its engine brought it. */
export type ToBring = Omit<Bring, "seed">

/** How long the door and the relay are asked before ssh beside them, as
 * the engine's own go has it (`OTHERS_FIRST` in by_row.rs). */
const OTHERS_FIRST = "3 seconds"

/** A line `banda by-ssh` prints: a word of the machine asked for as `id`,
 * or why it is brought no more. */
const Said = Schema.fromJsonString(
  Schema.Struct({
    id: Schema.Number,
    held: Schema.optional(Schema.Unknown),
    refused: Schema.optional(Schema.Struct({ message: Schema.String })),
  })
)

/** A machine brought or held is away, for `why`. */
export const away = (why: string): Held => ({ reach: { state: "away", why } })
const isLive = (held: Held) => held.reach.state === "live"

/** The one `banda by-ssh` of main, for the key whose seed is `seed`:
 * started with the first machine asked of it, and ended as none is. What
 * it keeps meanwhile is in a folder made for it, which goes after it. */
export const childThatBrings = (
  banda: Effect.Effect<string, never, ChildProcessSpawner.ChildProcessSpawner>,
  env: Record<string, string>,
  seed: string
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
        const hears = new Map<number, Queue.Queue<Held, Cause.Done>>()
        yield* Effect.forkScoped(
          Stream.fromQueue(asks).pipe(
            Stream.encodeText,
            Stream.run(child.stdin),
            Effect.ignore
          )
        )
        const says = (line: string) =>
          Effect.map(Schema.decodeUnknownEffect(Said)(line), (said) => {
            const queue = hears.get(said.id)
            if (queue === undefined) return
            // What the engine's own stream says, which main takes so too.
            if (said.held !== undefined)
              return void Queue.offerUnsafe(queue, said.held as Held)
            Queue.offerUnsafe(
              queue,
              away(said.refused?.message ?? "it is brought no more")
            )
            Queue.endUnsafe(queue)
          }).pipe(Effect.ignore)
        yield* Effect.forkScoped(
          lines(child).pipe(
            Stream.runForEach(says),
            Effect.ignore,
            // It ended: what it brought is reached no more.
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
    return (ask: ToBring) =>
      Stream.callback<Held>((queue) =>
        Effect.gen(function* () {
          const { asks, hears, next } = yield* RcRef.get(one)
          const id = ++next.id
          const say = (bring?: object) =>
            Queue.offerUnsafe(asks, `${JSON.stringify({ id, bring })}\n`)
          yield* Effect.acquireRelease(
            Effect.sync(() => {
              hears.set(id, queue)
              say({ ...ask, seed })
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
              Queue.offerUnsafe(
                queue,
                away(`ssh did not start: ${error.message}`)
              )
              Queue.endUnsafe(queue)
            })
          )
        )
      )
  })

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
