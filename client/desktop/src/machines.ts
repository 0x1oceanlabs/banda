/**
 * The bridge's answers of the machines' engines, beside the root (ADR
 * 0089, decision 9): this machine's own (engine.ts), and those of the
 * machines in `hosts.toml`, which the page adds, takes out, tests,
 * starts and stops (hosts.ts, ADR 0081, ADR 0095). The root spreads them
 * into its table.
 */
import { Effect, Schema, Stream } from "effect"
import {
  type Answers,
  Engine,
  none,
  Refused,
  tellPage,
  text,
} from "@banda/desktop-kit"
import { BRIDGE } from "./bridge"
import { OwnEngine } from "./engine"
import { signedHello } from "./forward"
import { ownHands } from "./handed"
import { Hosts } from "./hosts"
import { terminalArgs } from "./ssh"

/** The machines as the page is told them: this machine's own engine
 * first, with no name (#3583), then the other machines. */
export const machinesNow = Effect.zipWith(
  OwnEngine.use((engine) => engine.here),
  Hosts.use((hosts) => hosts.current),
  (here, hosts) => [here, ...hosts]
)

/** The same, each time one changes. */
export const machinesChanges = Stream.unwrap(
  Effect.gen(function* () {
    const { heres } = yield* OwnEngine
    const { changes } = yield* Hosts
    return Stream.zipLatestWith(heres, changes, (here, hosts) => [
      here,
      ...hosts,
    ])
  })
)

/** The parts of the bridge's table answered here. */
type Machines = Pick<
  typeof BRIDGE,
  | "engine"
  | "hosts"
  | "hostEngine"
  | "sign"
  | "hostStart"
  | "hostPair"
  | "hostAdd"
  | "hostSet"
  | "hostRemove"
  | "hostTest"
  | "hostInstall"
  | "hostInstallCancel"
  | "hostTerminal"
  | "hostInstalling"
  | "hostStop"
  | "sshSuggestions"
  | "hostDoor"
  | "hostAsk"
  | "hostJoin"
>

/**
 * Main's answers to the page's channels of the machines. `latency` is
 * for tests only: how many ms late the page hears what an engine says, as
 * from a host far away (`Address.latency`); 0 is none.
 */
export function machinesAnswers(latency: number) {
  /** An engine's address, with the tests' latency. */
  const late = <A extends { url: string }, E, R>(
    address: Effect.Effect<A, E, R>
  ) => (latency ? Effect.map(address, (at) => ({ ...at, latency })) : address)
  return {
    // Stopped, not by Quit Banda, it says so: the page's Panes do too.
    engine: [none, () => OwnEngine.use((engine) => late(engine.reached))],
    // The other machines' engines, through ssh (hosts.ts, ADR 0081), as
    // far as this one's in a test.
    hosts: { current: [none, () => machinesNow] },
    hostEngine: [
      text,
      ([name]) => Hosts.use((hosts) => late(hosts.address(name))),
    ],
    sign: [text, ([message]) => signedHello(message)],
    // No name is this machine's own engine, stopped (ADR 0124).
    hostStart: [
      text,
      ([name]) =>
        name === ""
          ? OwnEngine.use((engine) => engine.start)
          : Hosts.use((hosts) => hosts.start(name)),
    ],
    // No name is this machine's own engine, as after it joined a network.
    hostPair: [
      text,
      ([name]) =>
        name === ""
          ? OwnEngine.use((engine) => engine.pair)
          : Hosts.use((hosts) => hosts.pair(name)),
    ],
    hostAdd: [
      Schema.Tuple([
        Schema.Struct({
          name: Schema.optionalKey(Schema.String),
          ssh: Schema.String,
          banda: Schema.optionalKey(Schema.String),
        }),
      ]),
      ([machine]) => Hosts.use((hosts) => hosts.add(machine)),
    ],
    hostSet: [
      Schema.Tuple([
        Schema.String,
        Schema.Struct({
          ssh: Schema.optionalKey(Schema.String),
          banda: Schema.optionalKey(Schema.String),
        }),
      ]),
      ([name, change]) => Hosts.use((hosts) => hosts.set(name, change)),
    ],
    // One its own machine's engine hands is let go of there too.
    hostRemove: [
      Schema.Tuple([Schema.String, Schema.NullOr(Schema.String)]),
      ([name, hostKey]) =>
        Effect.flatMap(ownHands, ({ unhand }) =>
          Hosts.use((hosts) => hosts.remove(name, unhand, hostKey ?? undefined))
        ),
    ],
    hostTest: [
      Schema.Tuple([Schema.String, Schema.NullOr(Schema.String)]),
      // An empty `banda` is none, as Add's.
      ([ssh, banda]) =>
        Hosts.use((hosts) => hosts.test(ssh, banda || undefined)),
    ],
    hostInstall: [
      text,
      ([ssh], event) =>
        Hosts.use((hosts) =>
          hosts.install(ssh, (line) =>
            tellPage(event.sender, BRIDGE.hostInstalling.listen, {
              ssh,
              line,
            })
          )
        ),
    ],
    hostInstallCancel: [
      text,
      ([ssh]) => Hosts.use((hosts) => hosts.cancelInstall(ssh)),
    ],
    hostTerminal: [
      Schema.Tuple([Schema.String, Schema.String]),
      ([ssh, remote]) => Effect.sync(() => terminalArgs(ssh, remote)),
    ],
    // Its lines go to the page that asked, as they come.
    hostInstalling: {},
    hostStop: [
      Schema.Tuple([Schema.String, Schema.Boolean]),
      ([name, force]) => Hosts.use((hosts) => hosts.stop(name, force)),
    ],
    sshSuggestions: [none, () => Hosts.use((hosts) => hosts.suggestions)],
    hostDoor: [
      Schema.Tuple([
        Schema.String,
        Schema.NullOr(
          Schema.Struct({ hostKey: Schema.String, secret: Schema.String })
        ),
      ]),
      ([door, invited]) =>
        Hosts.use((hosts) => hosts.door(door, invited ?? undefined)),
    ],
    hostAsk: [
      text,
      ([message]) =>
        Hosts.use((hosts) => hosts.asked(message)).pipe(
          Effect.flatMap((signed) =>
            signed === undefined
              ? Effect.fail(
                  new Refused({
                    message: "This window signs only its own ask at a door.",
                  })
                )
              : Effect.succeed(signed)
          )
        ),
    ],
    hostJoin: [
      Schema.Tuple([
        Schema.Struct({
          name: Schema.String,
          door: Schema.String,
          hostKey: Schema.String,
          device: Schema.String,
        }),
      ]),
      // Handed this device on its own machine, it is reached as any
      // machine handed (handed.ts).
      ([machine]) =>
        Effect.flatMap(ownHands, ({ hand }) =>
          Hosts.use((hosts) =>
            hosts.join(
              machine,
              hand({
                name: machine.name,
                host_key: machine.hostKey,
                door: machine.door,
                device: machine.device,
              })
            )
          )
        ),
    ],
  } satisfies Answers<Machines, OwnEngine | Hosts | Engine>
}
