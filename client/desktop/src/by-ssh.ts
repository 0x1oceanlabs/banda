/** What this machine's engine does by ssh for the window (#3380). */
import type { Answer, MethodOf, Params } from "@banda/contract"
import type {
  Bring,
  Installing,
  OpenPort,
  PortHere,
  StoppedThere,
  StopThere,
  Tried,
  TrySsh,
} from "@banda/contract/network"
import type { Refused } from "@banda/desktop-kit"
import { Effect, Stream } from "effect"

/** The Person asks the engine to test, install, stop or open a port.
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

/** What the engine answers, or says until it ends it; or why it would
 * not. */
export type Asks = {
  readonly asks: <K extends "call" | "command", M extends MethodOf<K>>(
    kind: K,
    method: M,
    params: Params<M>
  ) => Effect.Effect<Answer<M>, Refused>
  readonly hears: <M extends MethodOf<"stream">>(
    method: M,
    params: Params<M>
  ) => Stream.Stream<Answer<M>, Refused>
}

export const bySshOf = ({ asks, hears }: Asks): BySsh => ({
  test: (at) => asks("call", "network.try_ssh", at),
  install: (ssh) =>
    Stream.fromEffect(asks("command", "network.install", { ssh })).pipe(
      // A restarted engine knows of no Install there. The stream ends.
      Stream.flatMap(() =>
        Stream.catchTag(
          hears("network.installing", { ssh }),
          "Refused",
          () => Stream.empty
        )
      )
    ),
  cancelInstall: (ssh) =>
    Effect.asVoid(asks("command", "network.cancel_install", { ssh })),
  stop: (ask) => asks("command", "network.stop_there", ask),
  open: (ask) => hears("network.open_port", ask),
})
