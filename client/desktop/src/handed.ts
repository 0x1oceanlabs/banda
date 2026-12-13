/**
 * The other machines of this machine's network, as main reads them: from
 * the engine it runs beside (engine.ts), which says those this device
 * was handed, now and as they change (`network.machines`; ADR 0152,
 * decision 6). `Hosts.hand` reaches each at its door, beside the hosts
 * of `hosts.toml` (ADR 0164, decision 8; ADR 0020).
 *
 * Main reads them itself, with no page between: they are reached before
 * the window draws, and while it shows another machine's Tasks. Its
 * client is a program on the machine, so it names the device the window
 * is there, as the engine paired it (`OwnEngine.reached`); a window that
 * was not paired is no device, and is handed none. The stream is heard
 * again from each boot of the engine; one that ends it, as an engine
 * from before it said them does, hands none until its next.
 */
import type { Machine } from "@banda/contract/network"
import { Engine, Refused } from "@banda/desktop-kit"
import { Effect, Layer, Queue, Stream } from "effect"
import { bootsOf, OwnEngine } from "./engine"
import { Hosts } from "./hosts"

/** The device this window is on its own machine, as `own` paired it;
 * refused where it is not paired there, or its engine stopped. */
const deviceOf = (own: OwnEngine["Service"]) =>
  Effect.gen(function* () {
    const at = yield* Effect.mapError(
      own.reached,
      (stopped) => new Refused(stopped)
    )
    if (!("door" in at))
      return yield* new Refused({
        message:
          "This window is not paired with its own machine's engine, so it keeps no other machine: start Banda again.",
      })
    return at.door.device
  })

/** Hands this window's device another machine on its own machine's
 * engine (`OwnEngine.hand`), and lets it go of one (`network.unhand`), as
 * the Person adds and removes it. */
export const ownHands = Effect.gen(function* () {
  const client = yield* Engine.use((engine) => engine.client)
  const own = yield* OwnEngine
  return {
    hand: own.hand,
    unhand: (hostKey: string) =>
      Effect.flatMap(deviceOf(own), (device) =>
        Effect.tryPromise({
          try: () =>
            client.command("network.unhand", { device, host_key: hostKey }),
          catch: (error) =>
            new Refused({
              message: `This machine's engine did not let it go: ${error instanceof Error ? error.message : String(error)}`,
            }),
        })
      ).pipe(Effect.asVoid),
  }
})

/** Follows the machines handed, while main runs. */
export const handedLayer = Layer.effectDiscard(
  Effect.gen(function* () {
    const client = yield* Engine.use((engine) => engine.client)
    const hosts = yield* Hosts
    const own = yield* OwnEngine
    /** The machines the engine says `device` reaches, each time, until
     * it ends the stream. */
    const machines = (device: string) =>
      Stream.callback<readonly Machine[]>((queue) =>
        Effect.acquireRelease(
          Effect.sync(() =>
            client.stream(
              undefined,
              "network.machines",
              { device },
              (now) => Queue.offerUnsafe(queue, now),
              (refusal) => {
                // An engine that stops ends it too, and says nothing.
                if (refusal)
                  console.error(
                    `banda: this machine's engine says no machines of its network: ${refusal.message}`
                  )
                Queue.endUnsafe(queue)
              }
            )
          ),
          (stop) => Effect.sync(stop)
        )
      )
    /** The device the window is at this boot's door, once it is paired;
     * none where it is not, or the engine was stopped meanwhile. */
    const device = deviceOf(own).pipe(
      Effect.catch(() => Effect.succeed(undefined))
    )
    yield* Effect.forkScoped(
      bootsOf(client).pipe(
        Stream.switchMap(() =>
          Stream.unwrap(
            Effect.map(device, (is) =>
              // No device, and a stream that ended: handed none.
              Stream.concat(
                is === undefined ? Stream.empty : machines(is),
                Stream.make<readonly Machine[][]>([])
              )
            )
          )
        ),
        Stream.runForEach(hosts.hand)
      )
    )
  })
)
