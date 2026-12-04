/**
 * The look as the window follows it: its own machine's, which that
 * machine's engine serves (ADR 0146, decision 3). Main asks the engine it
 * runs beside (engine.ts), also while the window shows another machine's
 * Tasks: `look.read`, and again each time `look.changed` says another
 * `rev`. This keeps the last look and hands each new one to whoever
 * listens (ADR 0007, decision 10; ADR 0020).
 *
 * It waits for the engine as main's client does: a look asked while the
 * engine starts comes once it is up. While the engine is away the last
 * look stays; the client hears the stream again once it is back, and the
 * same `rev` then reads nothing. A read that fails is asked again the
 * next time its `rev` is said. A stream the engine ends is heard again
 * from the engine's next boot, and no sooner: an engine from before it
 * served a look refuses it, which is said once, and the one an update
 * starts is asked then.
 */
import {
  type Look as LookValue,
  shown,
  windowGround,
} from "@banda/contract/look"
import { Engine, Look } from "@banda/desktop-kit"
import {
  Console,
  Effect,
  Layer,
  Option,
  Queue,
  Stream,
  SubscriptionRef,
} from "effect"
import { known } from "./child"

/** The look's layer: see `Look` (@banda/desktop-kit). */
export const lookLayer = Layer.effect(Look)(
  Effect.gen(function* () {
    const client = yield* Engine.use((engine) => engine.client)
    const look = yield* SubscriptionRef.make(Option.none<LookValue>())
    /** Each boot of the engine, as main's client opens on it. */
    const boots = Stream.callback<string>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() =>
          client.watch((status) => {
            if (status.state === "open") Queue.offerUnsafe(queue, status.boot)
          })
        ),
        (stop) => Effect.sync(stop)
      )
    ).pipe(Stream.changes)
    /** Each `rev` the engine says of its look, until it ends the stream. */
    const revs = Stream.callback<string>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() =>
          client.stream(
            undefined,
            "look.changed",
            {},
            (changed) => Queue.offerUnsafe(queue, changed.rev),
            (refusal) => {
              // An engine that stops ends it too, and says nothing.
              if (refusal)
                console.error(
                  `banda: this machine's engine serves no look, so the window keeps the one it shows: ${refusal.message}`
                )
              Queue.endUnsafe(queue)
            }
          )
        ),
        (stop) => Effect.sync(stop)
      )
    )
    /** The `rev` of the look kept. */
    let kept: string | undefined
    /** Reads the look the engine says is `rev`, one read at a time, so
     * the last one said is the last one kept. */
    const read = (rev: string) =>
      rev === kept
        ? Effect.void
        : Effect.tryPromise(() => client.call("look.read", {})).pipe(
            Effect.flatMap((now) =>
              SubscriptionRef.set(look, Option.some(now))
            ),
            Effect.andThen(Effect.sync(() => (kept = rev))),
            Effect.catch((error) =>
              Console.error("banda: the look was not read:", error.cause)
            )
          )
    yield* Effect.forkScoped(
      boots.pipe(
        Stream.switchMap(() => revs),
        Stream.runForEach(read)
      )
    )
    return {
      current: Effect.map(SubscriptionRef.get(look), Option.getOrNull),
      changes: known(look),
    }
  })
)

/** The first look, or none once `within` ms went by without one: the
 * window waits that long to open in its colours. The look comes as the
 * engine answers, at once from one that runs, and a few hundred ms
 * later from one main starts, so `within` only bounds the wait for an
 * engine that does not start or serves no look. A window opened without
 * its look shows Banda's own until it comes, and on Linux lets no
 * desktop through until its next start (os-window/material.ts). */
export const firstLook = (within: number) =>
  Look.use((look) =>
    look.changes.pipe(
      Stream.runHead,
      Effect.timeoutOption(within),
      Effect.map((first) => Option.getOrNull(Option.flatten(first)))
    )
  )

/** The colour the window paints before the page draws, when it is hex. */
export function firstFrame(
  look: LookValue,
  systemDark: boolean
): string | undefined {
  return windowGround(shown(look, systemDark).colors["--background"])
}
