/**
 * Other machines' engines, as the window keeps them (ADR 0081, decision
 * 4). `hosts.toml`, in the config folder, names each host; only main
 * reads it, and writes it as the page adds, changes or takes out a host,
 * its comments, its other hosts and a hand edit made meanwhile kept
 * (`rewrite`). It applies as it changes (ADR 0095, decision 9): a host
 * that comes is reached, one that goes is let go of, and one whose
 * `ssh` or `banda` changed is reached again. Beside the file's are the
 * machines this device was handed (`hand`), reached at their doors or
 * relays and not written there.
 *
 * How each is reached, at its door on the tailnet or over ssh, and said
 * live or away, is routes.ts's: this keeps which hosts there are, their
 * states as the page reads them, and what the page asks of them (add,
 * join, change, take out, Test, start, Stop Banda).
 *
 * Test asks what is at an address and starts nothing there (#837): what
 * the machine is and its own name and icon, the `banda` found and its
 * build, and whether its engine runs, as `banda status` says. Stop Banda
 * there is that machine's own `banda stop`.
 */
import { mkdirSync, watch } from "node:fs"
import { homedir, hostname } from "node:os"
import { basename, dirname, join } from "node:path"
import { Refused } from "@banda/desktop-kit"
import {
  type DoorFound,
  type RelayRefused,
  doorSocket,
  doorWords,
  type EngineAt,
  type HostEntry,
  type HostState,
  type HostTest,
} from "@banda/core"
import { askBy, type DeviceKey, ORIGIN } from "./key"
import {
  Cause,
  Console,
  Context,
  Deferred,
  Effect,
  Fiber,
  Layer,
  Option,
  Queue,
  Semaphore,
  Stream,
  SubscriptionRef,
} from "effect"
import { ChildProcessSpawner } from "effect/process"
import { helloTo, type Invited } from "@banda/contract"
import type { Machine } from "@banda/contract/network"
import { moved, wasOf } from "./doors-moved"
import {
  addedTo,
  addressRefusal,
  DESTINATION,
  hostsIn,
  noHostWords,
  reachedBy,
  refusalOf,
  removedFrom,
  rewrite,
  setOf,
  tableOf,
  tablesIn,
  textOf,
} from "./hosts-file"
import { OwnEngine } from "./engine"
import { Program, versionOf } from "./program"
import {
  cleaned,
  DEVICE,
  type Door,
  HOST_KEY,
  keep,
  lineAt,
  type Link,
  type Listed,
  isDoor,
  ownOf,
  provedBy,
  provedKept,
  unproved,
  RELAY,
  type Run,
  type Tell,
  type Times,
  TIMES,
  whereOf,
} from "./routes"
import {
  addedAs,
  handedFrom,
  joinedOf,
  machineOf,
  type Named,
  nameFrom,
} from "./joined"

/** `hosts.toml`'s `text` with `machine` added (`addedTo`), and the entry
 * written: its name made from `ssh`, or from its door's address, when it
 * has none. Or why not: a host Banda refuses, a name taken, or a machine
 * there already. */
export function addOf(
  text: string,
  machine: {
    name?: string
    ssh?: string
    door?: string
    banda?: string
    relay?: string
  }
): { text: string; value: Listed } | { why: string } {
  const taken = tablesIn(tableOf(text))
  const at =
    machine.ssh ?? (machine.door === undefined ? "" : doorWords(machine.door))
  const entry: Listed = {
    name: machine.name || nameFrom(at, taken),
    ...(machine.ssh === undefined ? {} : { ssh: machine.ssh }),
    ...(machine.door === undefined ? {} : { door: machine.door }),
    ...(machine.banda ? { banda: machine.banda } : {}),
    ...(machine.relay === undefined ? {} : { relay: machine.relay }),
  }
  const why = refusalOf(entry, taken) ?? reachedBy(entry, taken)
  if (why) return { why }
  const added = addedTo(text, entry)
  return "why" in added ? added : { text: added.text, value: entry }
}

/** Whether `one` is reached as this machine's engine holds it and by no
 * ssh: that hold moves to a road the machine says anew by itself. */
const heldAlone = (one: Listed) =>
  one.handed !== undefined && one.ssh === undefined

/** What changes from hosts `before` to hosts `after`, by name: the hosts
 * that come, those that go, and those whose `ssh`, `door` or `banda`
 * changed, which are reached again: a road alone, of one its engine holds
 * (`heldAlone`), changes nothing here. */
export function diffOf(before: readonly Listed[], after: readonly Listed[]) {
  const was = new Map(before.map((one) => [one.name, one]))
  const now = new Set(after.map(({ name }) => name))
  const names = (list: readonly Listed[]) => list.map(({ name }) => name)
  return {
    added: names(after.filter(({ name }) => !was.has(name))),
    removed: names(before.filter(({ name }) => !now.has(name))),
    changed: names(
      after.filter((one) => {
        const old = was.get(one.name)
        return (
          old &&
          (old.ssh !== one.ssh ||
            old.banda !== one.banda ||
            (!heldAlone(one) &&
              (old.door !== one.door || old.relay !== one.relay)) ||
            old.handed?.hostKey !== one.handed?.hostKey ||
            old.handed?.device !== one.handed?.device)
        )
      })
    ),
  }
}

/** The Hosts of an ssh config's `text` to suggest for Add, in their
 * order, once each: no pattern (`*`, `?`, `!`), none that is not a
 * destination Banda takes, and none of a machine `taken` reaches already.
 * A Match names no Host. */
export function suggestionsOf(
  text: string,
  taken: readonly Listed[]
): string[] {
  const reached = new Set(
    taken.flatMap(({ ssh }) => (ssh === undefined ? [] : [machineOf(ssh)]))
  )
  const found = new Set<string>()
  for (const line of text.split(/\r?\n/)) {
    const [, keyword, rest = ""] =
      /^\s*(\w+)(?:\s*=\s*|\s+)(.*)$/.exec(line) ?? []
    if (keyword?.toLowerCase() !== "host") continue
    // A quoted name is one word, as ssh reads it; one with a space or a
    // quote left is no destination.
    for (const [word, quoted] of rest
      .replace(/\s#.*$/, "")
      .matchAll(/"([^"]*)"|\S+/g)) {
      const alias = quoted ?? word
      if (
        alias &&
        !/[*?!]/.test(alias) &&
        DESTINATION.test(alias) &&
        !reached.has(machineOf(alias))
      )
        found.add(alias)
    }
  }
  return [...found]
}

/** How long `hosts.toml` is left alone after a change before it is read,
 * as an editor may write it in steps. */
const SETTLE = 300

/** A host as main keeps it: its entry, which the page's Settings show
 * and change, its state, its address while live, which go at it this is,
 * and what starts the next go at once while it is stopped or refused. */
type Kept = {
  readonly name: string
  readonly ssh?: string
  readonly door?: string
  readonly banda?: string
  readonly relay?: string
  readonly link: Link
  readonly address?: EngineAt
  readonly go: number
  readonly next?: Deferred.Deferred<void>
}

/**
 * Calls `back` each time this machine's network is back: `online`, asked
 * every `every` ms, says it is there after it said it was not. Main tries
 * the machines that are away again then (`Hosts.woke`), as when it wakes.
 * Its timer keeps no process running; how to stop it.
 */
export function onBack(online: () => boolean, back: () => void, every = 3000) {
  let was = online()
  const timer = setInterval(() => {
    const now = online()
    if (now && !was) back()
    was = now
  }, every)
  timer.unref()
  return () => clearInterval(timer)
}

/** Other machines' engines (the module's words). */
export class Hosts extends Context.Service<
  Hosts,
  {
    /** Each host of `hosts.toml`, as it is now, with its entry there. */
    readonly current: Effect.Effect<HostState[]>
    /** The hosts, now and each time one changes. */
    readonly changes: Stream.Stream<HostState[]>
    /** Where the page may connect besides this machine
     * (os-window/page.ts), each a door's host with its port where it has
     * one: the doors the hosts are reached at now, and the last one `door`
     * found, which the page asks at next. A machine reached through its
     * relay is at this machine's loopback, and names none. */
    readonly doors: Effect.Effect<readonly string[]>
    /** Where host `name`'s engine listens: it waits
     * while the host connects, and while its engine is stopped there, and
     * tries a refused one again at once; it fails for one refused, or not
     * in `hosts.toml`, or taken out of it meanwhile. */
    readonly address: (name: string) => Effect.Effect<EngineAt, Refused>
    /** Where host `name`'s engine listens now; none
     * while it is not live, and for one not in `hosts.toml`. For a gesture,
     * which goes now or says why not (ADR 0106, law 4), where `address`
     * would wait for the link. */
    readonly addressNow: (name: string) => Effect.Effect<EngineAt | undefined>
    /** As `address`, for a read of a file's bytes: it waits while the link
     * is down, and starts no go of its own, so it fails at once for one
     * refused. Whatever a page asks for, it is no one asking to try that
     * machine again. */
    readonly addressWhenBack: (name: string) => Effect.Effect<EngineAt, Refused>
    /** This device's signature of the page's `hello` to the door of a
     * host that is live at its door now; none for anything else. */
    readonly signed: (message: string) => Effect.Effect<string | undefined>
    /** Starts host `name` again at once when its engine is stopped there
     * or it is refused, and tries one that is away again at once, as the
     * Person asks; it fails for one not in `hosts.toml`. */
    readonly start: (name: string) => Effect.Effect<void, Refused>
    /** Goes to host `name` again at once while it is live, which pairs
     * this device there anew: the page's session there was ended as
     * revoked, as this device is another there now (ADR 0164). One that
     * is not live stays as it is.  */
    readonly pair: (name: string) => Effect.Effect<void>
    /** This machine woke from sleep: each host that is away, or in a go
     * begun before the sleep, is tried again at once, its door on the
     * tailnet first. A live, stopped or refused one stays as it is. */
    readonly woke: Effect.Effect<void>
    /** Adds `machine` to `hosts.toml`, as a `[[hosts]]` at its end, and
     * reaches it at once: its name made from `ssh` when it has none. The
     * entry written; it fails for one refused, or one whose name is
     * there already, or whose machine is at this address or another. */
    readonly add: (machine: {
      name?: string
      ssh: string
      banda?: string
    }) => Effect.Effect<HostEntry, Refused>
    /** What answers at `door`, an address a door is served at, by the
     * line a door says of itself: the machine's own name, as it says it,
     * and its host key; and this device's key and name, to ask there by
     * (ADR 0152, decision 1); or, for an invitation's link at a relay
     * that refuses this device, the relay's words and this device's key.
     * An invitation's secret goes to this machine's engine's dial there
     * alone. It fails for an address Banda takes for no door, one nothing
     * answers at, and what is not Banda's door. */
    readonly door: (
      door: string,
      invited?: Invited
    ) => Effect.Effect<DoorFound | RelayRefused, Refused>
    /** This device's signature of the page's `ask` at a door; none for
     * anything else. */
    readonly asked: (message: string) => Effect.Effect<string | undefined>
    /** Adds the machine at `door`, which let this device in as `device`
     * and proved `hostKey` to the page. At a door, `handed` hands it to
     * this device on its own machine's engine (`network.hand`; ADR 0164,
     * decision 8), and it is reached as a machine handed, with nothing
     * written to `hosts.toml`: its entry once it is reached. At a relay's
     * address, handed so by this window itself, and a `[[hosts]]` with
     * that `relay` alone, by `name`: the entry written. It fails for a door refused, a machine another host
     * is, or one not reached by then. */
    readonly join: (
      machine: { door: string; hostKey: string; device: string; name: string },
      handed: Effect.Effect<void, Refused>
    ) => Effect.Effect<HostEntry, Refused>
    /** Takes the machines this device's own machine says it was handed
     * (`network.machines`; ADR 0152, decision 6; handed.ts), as a browser
     * does, and checks each as another machine's word: each reached at
     * its door, or through its relay where it was handed no door, as the
     * device it is there, beside the hosts of `hosts.toml`, which win
     * where both name one machine. They are not written to the file:
     * handed none, they go. */
    readonly hand: (machines: readonly Machine[]) => Effect.Effect<void>
    /** Changes host `name`'s `ssh` or `banda` in `hosts.toml`, in place,
     * the rest as it was, and reaches it again; an empty `banda` is none.
     * One handed gets a row by its door that keeps them, its pairing
     * this machine's engine's; one with no door keeps none, and is
     * refused.
     * The entry written; it fails for a host not there, an address
     * refused, or one of a machine another host reaches. */
    readonly set: (
      name: string,
      change: { ssh?: string; banda?: string }
    ) => Effect.Effect<HostEntry, Refused>
    /** Takes host `name` out of `hosts.toml`, the rest as it was, and ends
     * its ssh. One this machine's engine hands this device is let go of
     * there too, by `unhand` and its host key, as it would come back: by
     * the `hostKey` its row showed handed, whatever its name is now
     * (#3020). */
    readonly remove: (
      name: string,
      unhand: (hostKey: string) => Effect.Effect<void, Refused>,
      hostKey?: string
    ) => Effect.Effect<void, Refused>
    /** What is at `ssh`, with `banda` or this build's own, starting
     * nothing there. */
    readonly test: (
      ssh: string,
      banda?: string
    ) => Effect.Effect<HostTest, Refused>
    /** Stops host `name`'s engine through its own `banda stop`, and holds
     * the host stopped until `start`, live or not: `working`, having
     * stopped nothing, while Agents work there, unless `force`. */
    readonly stop: (
      name: string,
      force: boolean
    ) => Effect.Effect<"stopped" | "working", Refused>
    /** The Hosts of the ssh config to suggest for Add (`suggestionsOf`). */
    readonly suggestions: Effect.Effect<string[]>
    /** Install: this build's engine put on the machine at `ssh`, where
     * Test found none, by `install.sh` there (ADR 0119, decision 8); each
     * line it says goes to `told` as it comes. The version in place and
     * its folder there. */
    readonly install: (
      ssh: string,
      told: (line: string) => void
    ) => Effect.Effect<{ version: string; path: string }, Refused>
    /** Cancel: ends the Install running at `ssh`, its ssh and so its
     * `install.sh` there, which leaves nothing half put in place. */
    readonly cancelInstall: (ssh: string) => Effect.Effect<void, Refused>
  }
>()("banda/Hosts") {
  /** The hosts of `file`; `sshConfig` is the ssh config the suggestions
   * come from. */
  static readonly layer = (
    file: string,
    {
      times = TIMES,
      sshConfig = join(homedir(), ".ssh", "config"),
      key,
      proved,
    }: {
      times?: Times
      sshConfig?: string
      /** This device's key, by which it pairs at the other machines'
       * doors and signs its hello to each. */
      key?: DeviceKey
      /** The file of the host keys the machines proved (`provedBy`). */
      proved?: string
    } = {}
  ) =>
    Layer.effect(Hosts)(
      Effect.gen(function* () {
        const spawner = yield* ChildProcessSpawner.ChildProcessSpawner
        const program = yield* Program
        // This machine's engine, which dials by host key for this device.
        const engine = yield* OwnEngine
        const scope = yield* Effect.scope
        const all = yield* SubscriptionRef.make<readonly Kept[]>([])
        // The addresses `door` found in this run of main, and whether each
        // is a relay's: the page may reach a door's as it asks there, and
        // `join` takes only one found, as what it was. One is let go of
        // as it is joined.
        const found = new Map<string, boolean>()
        const own = yield* Effect.cached(
          program.path.pipe(
            Effect.flatMap(versionOf),
            Effect.map(ownOf),
            Effect.orElseSucceed(() => ({ build: null, version: null })),
            Effect.provideService(
              ChildProcessSpawner.ChildProcessSpawner,
              spawner
            )
          )
        )
        const run: Run = {
          times,
          own,
          key: key?.public,
          proved,
          provedHere: {},
          // One handed claims no key (`provedBy`): the file's alone.
          reached: Effect.sync(() => fileHosts.map(whereOf)),
          dial: engine.dial,
          bring: engine.bring,
          hold: engine.hold,
          again: engine.again,
          hand: engine.hand,
          was: (host) => wasOf(host, run),
          // Not waited for: the go that proved it goes on meanwhile.
          claimed: (hostKey) =>
            Effect.suspend(() =>
              handed.some((one) => one.handed?.hostKey === hostKey)
                ? Effect.asVoid(Effect.forkIn(rejoin, scope))
                : Effect.void
            ),
        }
        /** The hosts reached now, by name: each one's entry, and the fiber
         * that keeps it reached. */
        const reached = new Map<
          string,
          { entry: Listed; fiber: Fiber.Fiber<unknown> }
        >()
        /** The text of `hosts.toml` last applied; none before the first. */
        let applied: string | undefined
        /** The hosts of `hosts.toml` as last applied, and those handed to
         * this device (`hand`), by the names their machines say. */
        let fileHosts: readonly Listed[] = []
        let handed: readonly Listed[] = []
        /** What each host that is a machine handed was handed by, by its
         * name, as `joined` last made them: one of the file's too, as the
         * engine hands it whatever the file says. */
        let handedAs = new Map<string, Door>()
        /** The names the machines handed were given (`joinedOf`). */
        const named: Named = new Map()
        /** Refuses the machine at `door`, or of `hostKey`, where a host is
         * it already: the file's, or one handed. */
        const notAdded = (door: string, hostKey: string) => {
          const already =
            addedAs(fileHosts, door, hostKey, run) ??
            [...handedAs].find(
              ([, at]) => at.door === door || at.hostKey === hostKey
            )?.[0]
          return already === undefined
            ? Effect.void
            : Effect.fail(
                new Refused({
                  message: `That machine is added already: it is ${already}.`,
                })
              )
        }
        /** The hosts to reach (`joinedOf`), and what each handed was
         * handed by, kept. */
        const joined = (): Listed[] => {
          const made = joinedOf(fileHosts, handed, run, named)
          handedAs = made.handedAs
          return made.hosts
        }
        /** One change of the hosts at a time: a read of `hosts.toml`, or a
         * write and its read. */
        const lock = yield* Semaphore.make(1)
        /** Host `name` as main keeps it now; none when it is not there. */
        const keptOf = (name: string) =>
          Effect.map(SubscriptionRef.get(all), (list) =>
            list.find((one) => one.name === name)
          )

        /** Keeps `host` reached, until the layer's scope closes or it goes
         * from `hosts.toml`; `stopped`, it first waits for the page to start
         * it, as the Person stopped its engine. */
        const reach = (host: Listed, stopped = false, start = true) =>
          Effect.gen(function* () {
            const change = (to: (one: Kept) => Kept) =>
              SubscriptionRef.update(all, (list) =>
                list.map((one) => (one.name === host.name ? to(one) : one))
              )
            const tell: Tell = {
              set: (link, address) =>
                change((one) => ({ ...one, link, address })),
              begin: (next, link = { state: "connecting" }) =>
                change((one) => ({
                  name: one.name,
                  ssh: one.ssh,
                  door: one.door,
                  banda: one.banda,
                  relay: one.relay,
                  link,
                  go: one.go + 1,
                  next,
                })),
            }
            // Shown stopped before its fiber runs, so `start` finds its wait.
            const held = stopped ? yield* Deferred.make<void>() : undefined
            if (held) yield* tell.begin(held, { state: "stopped" })
            const fiber = yield* Effect.forkIn(
              keep(host, tell, run, start, held),
              scope
            )
            reached.set(host.name, { entry: host, fiber })
          })

        /** Holds `host` stopped, as Stop Banda stopped its engine there: a
         * go that is on ends, and none starts until the page asks. A live host's door would say so in a few seconds;
         * an away or refused one would start the engine again at its next
         * try. Nothing, when `host` went from `hosts.toml` or changed
         * meanwhile. */
        const hold = (host: Listed) =>
          Effect.gen(function* () {
            const one = reached.get(host.name)
            if (one?.entry !== host) return
            if ((yield* keptOf(host.name))?.link.state === "stopped") return
            yield* Fiber.interrupt(one.fiber)
            yield* reach(host, true)
          })

        /** Makes the hosts reached `hosts`, in their order: a host that
         * went is let go of, and one that changed is reached anew,
         * without the address it had. */
        const apply = (hosts: readonly Listed[]) =>
          Effect.gen(function* () {
            const changes = diffOf(
              [...reached.values()].map(({ entry }) => entry),
              hosts
            )
            const ended = [...changes.removed, ...changes.changed]
            yield* Fiber.interruptAll(
              ended.map((name) => reached.get(name)!.fiber)
            )
            for (const name of ended) reached.delete(name)
            yield* SubscriptionRef.update(all, (before) =>
              hosts.map(({ name, ssh, door, banda, relay }): Kept => {
                const was = before.find((one) => one.name === name)
                return was && reached.has(name)
                  ? { ...was, door, relay }
                  : {
                      name,
                      ssh,
                      door,
                      banda,
                      relay,
                      link: { state: "connecting" },
                      go: was?.go ?? 0,
                    }
              })
            )
            for (const host of hosts)
              if (!reached.has(host.name)) yield* reach(host)
            return changes
          })

        /** Reads `hosts.toml` and applies it when it changed. A file that
         * is not TOML, as one saved half-written, or that cannot be read
         * leaves the hosts as they are, once they were read. */
        const reread = Effect.gen(function* () {
          const read = textOf(file)
          if ("text" in read && read.text === applied) return
          const first = applied === undefined
          const table = "text" in read ? tableOf(read.text) : read.why
          if (typeof table === "string" && !first)
            return yield* Console.error(
              `banda: ${file}: ${table}; the hosts stay as they were`
            )
          applied = "text" in read ? read.text : ""
          const { hosts, refused } =
            typeof table === "string"
              ? { hosts: [], refused: [table] }
              : hostsIn(table)
          for (const why of refused)
            yield* Console.error(`banda: ${file}: ${why}`)
          fileHosts = hosts
          const { added, removed, changed } = yield* apply(joined())
          if (first) return
          for (const [names, words] of [
            [added, "is added; Banda reaches it"],
            [removed, "is taken out"],
            [changed, "changed; Banda reaches it again"],
          ] as const)
            for (const name of names)
              yield* Console.info(`banda: ${file}: ${name} ${words}`)
        })
        yield* lock.withPermit(reread)
        yield* Effect.forkScoped(
          changesOf(file).pipe(
            Stream.debounce(SETTLE),
            Stream.runForEach(() => lock.withPermit(reread)),
            // A watch that failed hears nothing more: a last read, and the
            // log says so.
            Effect.catch((error) =>
              Console.error(
                `banda: ${file}: Banda no longer sees it change (${String(error)}); restart Banda after a change`
              ).pipe(Effect.andThen(lock.withPermit(reread)))
            )
          )
        )

        /** Changes `hosts.toml` as `edit` makes its text (`rewrite`), its
         * mode kept, then reads it as any change; gives what `edit` says
         * of it. */
        const change = <A>(
          edit: (text: string) => { text: string; value: A } | { why: string }
        ) =>
          lock.withPermit(
            Effect.suspend(() => {
              const done = rewrite(file, edit)
              return "why" in done
                ? Effect.fail(new Refused({ message: done.why }))
                : Effect.as(reread, done.value)
            })
          )

        /** Takes host `name` out of `hosts.toml` (`removedFrom`). */
        const takenOut = (name: string) =>
          change((text) => {
            const removed = removedFrom(text, name)
            return "why" in removed
              ? removed
              : { text: removed.text, value: undefined }
          })

        /** The hosts reached again, as `hosts.toml` and the machines
         * handed are now. */
        const rejoin = lock.withPermit(Effect.suspend(() => apply(joined())))

        /** Whether host `name` is one of `hosts.toml`'s. */
        const inFile = (name: string) =>
          fileHosts.some((one) => one.name === name)
        /** What host `name` was handed by, where its machine's engine
         * hands it: a row of the file or none. */
        const handedOf = (name: string) => handedAs.get(name)
        /** As `handedOf`, where host `name` has no row in the file. */
        const handedOnly = (name: string) =>
          inFile(name) ? undefined : handedOf(name)
        /** The host the machine of `hostKey` is once this machine's
         * engine handed it, as soon as it is, or none past `times.answer`. */
        const handedNow = (hostKey: string) =>
          SubscriptionRef.changes(all).pipe(
            Stream.map((now) =>
              now.find((one) => handedOf(one.name)?.hostKey === hostKey)
            ),
            Stream.filter((one) => one !== undefined),
            Stream.runHead,
            Effect.timeoutOption(times.answer),
            Effect.map(Option.flatten)
          )
        /** Writes `row`, the machine of `hostKey`, to `hosts.toml` once
         * `first` is done: refused before anything where the file would
         * not take it, or another host proved that key; else found by the
         * key it proves under what the row goes by, taken back where
         * `first` or the write fails. */
        const written = (
          row: Listed,
          hostKey: string,
          first: Effect.Effect<void, Refused> = Effect.void
        ) =>
          Effect.gen(function* () {
            const read = textOf(file)
            const made =
              "why" in read
                ? { why: `hosts.toml ${read.why}` }
                : addOf(read.text, row)
            if ("why" in made) return yield* new Refused({ message: made.why })
            if (!(yield* provedBy(made.value, hostKey, run)))
              return yield* new Refused({
                message:
                  "This machine is in your list already, under another name: remove one of them first.",
              })
            return yield* first.pipe(
              Effect.andThen(change((text) => addOf(text, row))),
              Effect.tapError(() => unproved(made.value, hostKey, run))
            )
          })

        // Once: what main kept of each machine before 4c-2b of #3045 goes
        // to this machine's engine (doors-moved.ts).
        yield* Effect.forkScoped(
          moved(fileHosts, run, { file, handedNow, takenOut })
        )

        const seen = (list: readonly Kept[]): HostState[] => {
          // The host key each proved, by what it goes by.
          const proved = Object.fromEntries(
            Object.entries(provedKept(run)).map(([key, at]) => [at, key])
          )
          return list.map((kept) => {
            const { name, ssh, door, banda, relay, link } = kept
            const by = handedOf(name)
            const only = handedOnly(name)
            const hostKey = by?.hostKey ?? proved[whereOf(kept)]
            return {
              name,
              ...(ssh !== undefined && { ssh }),
              ...(door !== undefined && { door }),
              ...(banda !== undefined && { banda }),
              ...(relay !== undefined && { relay }),
              ...(hostKey !== undefined && { hostKey }),
              ...(by !== undefined && { handed: true as const }),
              ...(only && !only.door && { relayAlone: true as const }),
              ...link,
            }
          })
        }
        /** Host `name` as it is now, and its next go started at once when
         * it waits in one of `states`. */
        const wake = (name: string, states: Link["state"][]) =>
          Effect.gen(function* () {
            const kept = yield* keptOf(name)
            if (!kept) return yield* noHost(name)
            if (kept.next && states.includes(kept.link.state))
              yield* Deferred.succeed(kept.next, undefined)
            return kept
          })
        /** Tries host `name` again at once, its door on the tailnet first,
         * when it is in one of `states`: the go or the wait it is in ends,
         * and its waits are short again. */
        const again = (name: string, states: Link["state"][]) =>
          Effect.gen(function* () {
            const one = reached.get(name)
            const kept = yield* keptOf(name)
            if (!one || !kept || !states.includes(kept.link.state)) return
            if (kept.link.state === "live")
              yield* Console.info(
                `banda: pairing window machine=${name} device=${kept.address?.door.device ?? "unknown"} attempt`
              )
            yield* Fiber.interrupt(one.fiber)
            yield* reach(one.entry, false, false)
          })
        /** Where host `name`'s engine listens once it does, or the refusal
         * of a go later than `past`. */
        const listening = (name: string, past: number) =>
          Effect.gen(function* () {
            const found = yield* SubscriptionRef.changes(all).pipe(
              Stream.map((list) => list.find((one) => one.name === name)),
              Stream.filter(
                (one) =>
                  one === undefined ||
                  one.address !== undefined ||
                  (one.link.state === "refused" && one.go > past)
              ),
              Stream.runHead
            )
            const one = Option.getOrUndefined(found)
            if (one?.address) return one.address
            if (one?.link.state !== "refused") return yield* noHost(name)
            return yield* new Refused({
              message: `${name}: ${one.link.why}`,
            })
          })
        return {
          current: Effect.map(SubscriptionRef.get(all), seen),
          changes: SubscriptionRef.changes(all).pipe(Stream.map(seen)),
          doors: Effect.map(SubscriptionRef.get(all), (list) =>
            doorHosts([
              ...list.map((one) => one.address?.url),
              ...[...found]
                .filter(([, relayed]) => !relayed)
                .map(([door]) => doorSocket(door)),
            ])
          ),
          address: (name: string) =>
            Effect.flatMap(wake(name, ["refused"]), (kept) =>
              // A refusal from the go that was asked past does not count.
              listening(name, kept.link.state === "refused" ? kept.go : -1)
            ),
          addressNow: (name: string) =>
            Effect.map(keptOf(name), (one) => one?.address),
          addressWhenBack: (name: string) => listening(name, -1),
          signed: (message: string) =>
            Effect.map(SubscriptionRef.get(all), (list) =>
              key &&
              list.some(
                ({ address }) =>
                  address !== undefined &&
                  helloTo(message, address.door.hostKey, ORIGIN)
              )
                ? key.sign(message)
                : undefined
            ),
          start: (name: string) =>
            Effect.flatMap(wake(name, ["stopped", "refused"]), (kept) =>
              // As it was when asked: one just woken is in its go already.
              kept.link.state === "away"
                ? lock.withPermit(again(name, ["away"]))
                : Effect.void
            ),
          pair: (name: string) => lock.withPermit(again(name, ["live"])),
          woke: lock.withPermit(
            Effect.gen(function* () {
              for (const name of [...reached.keys()])
                yield* again(name, ["away", "connecting"])
            })
          ),
          add: (machine) =>
            Effect.flatMap(engine.brings, (brings) =>
              brings
                ? change((text) => addOf(text, machine))
                : new Refused({
                    message:
                      "Banda on this machine has yet to restart into its update: add the machine once it has.",
                  })
            ),
          door: (door, invited) =>
            Effect.gen(function* () {
              const refuse = (message: string) => new Refused({ message })
              if (!key)
                return yield* refuse(
                  "A window served for development pairs with no machine."
                )
              // The host key an invitation's link names, where it does.
              const linked =
                invited !== undefined && HOST_KEY.test(invited.hostKey)
                  ? invited.hostKey
                  : undefined
              if (!isDoor(door) && !(linked && RELAY.test(door)))
                return yield* refuse(
                  "Banda reaches a machine at its door, an https address with no path, or through its relay by the link of its invitation."
                )
              // An invitation's link at a relay: this machine's engine
              // dials the key it names there (ADR 0177, decision 5).
              const answered = yield* answering(
                door,
                linked !== undefined,
                times.answer
              )
              let at = door
              let said = answered.line
              const { relayed } = answered
              if (relayed && linked !== undefined) {
                // Asked before the dial, which starts that machine's
                // connection anew, as a go would.
                const added = addedAs(fileHosts, door, linked, run)
                if (added)
                  return yield* refuse(
                    `That machine is added already: it is ${added} in hosts.toml.`
                  )
                // By the pass its secret makes, which this device is
                // let in by before it is paired there (#4960).
                const dialled = yield* run.dial(linked, door, {
                  pass: invited?.secret,
                })
                if (dialled === undefined)
                  return yield* refuse(
                    `This machine's engine did not dial through ${door}.`
                  )
                // Its words, and this device's key as the relay's list
                // takes it, which the Person sends to whoever keeps it.
                if ("refused" in dialled)
                  return {
                    refused: dialled.refused,
                    key: Buffer.from(key.public, "base64url").toString("hex"),
                  }
                at = `http://127.0.0.1:${dialled.port}`
                said = yield* lineAt(at, RELAY_WAIT)
              }
              const [, says, hostKey] = BANDA_LINE.exec(said ?? "") ?? []
              if (said === undefined)
                return yield* refuse(`Nothing answers at ${door}.`)
              // Another machine's word, cleaned as a Welcome's name is.
              const name = cleaned(says, 16)
              if (name === null || hostKey === undefined)
                return yield* refuse(
                  `What answers at ${door} is not the door of a Banda engine.`
                )
              // What iroh dialled is that key's alone, and an invitation
              // is its machine's: the door must say the key it names.
              if (linked !== undefined && hostKey !== linked)
                return yield* refuse(
                  `${name} is not the machine that made this invitation.`
                )
              // Said before this device asks there: an asking allowed, or
              // an invitation used, for a machine that is added already
              // would be spent on nothing.
              yield* notAdded(door, hostKey)
              found.set(door, relayed)
              return {
                name,
                hostKey,
                key: key.public,
                device: hostname(),
                ...(relayed ? { at } : {}),
              }
            }),
          asked: (message: string) =>
            Effect.sync(() =>
              key && askBy(message, key.public) ? key.sign(message) : undefined
            ),
          join: ({ door, hostKey, device, name }, handed) =>
            Effect.gen(function* () {
              const refuse = (message: string) => new Refused({ message })
              if (!HOST_KEY.test(hostKey))
                return yield* refuse("That is no door and host key of Banda's.")
              if (!DEVICE.test(device))
                return yield* refuse("That is no device of a machine's.")
              yield* notAdded(door, hostKey)
              // A door or a relay as `door` found it: what answered there,
              // never what a probe now fails to hear.
              const relayed = found.get(door)
              if (relayed === undefined)
                return yield* refuse(
                  `Banda joins a machine where it asked first: ask at ${door} again.`
                )
              found.delete(door)
              if (relayed) {
                // This machine's engine keeps its pairing, and its row its
                // name and its relay, found by the host key it proved
                // under that name; written once the engine handed it, so
                // its first go has it.
                const entry: Listed = {
                  name: nameFrom(name.toLowerCase(), fileHosts),
                  relay: door,
                }
                return yield* written(
                  entry,
                  hostKey,
                  run
                    .hand({
                      name: entry.name,
                      host_key: hostKey,
                      device,
                      relay: door,
                    })
                    .pipe(Effect.andThen(handedNow(hostKey)))
                )
              }
              // Heard first, so its coming is not missed.
              const listed = yield* Effect.forkScoped(handedNow(hostKey))
              yield* handed
              const one = yield* Fiber.join(listed)
              if (Option.isNone(one))
                return yield* refuse(
                  "This machine's engine kept it, but this window has not heard so yet. It shows once it does."
                )
              return { name: one.value.name, door }
            }).pipe(Effect.scoped),
          hand: (machines) =>
            Effect.suspend(() => {
              const now = handedFrom(machines)
              if (JSON.stringify(now) === JSON.stringify(handed))
                return Effect.void
              handed = now
              return Effect.asVoid(rejoin)
            }),
          set: (name, to) =>
            Effect.suspend(() => {
              const at = handedOnly(name)
              if (at === undefined)
                return change((text) => setOf(text, name, to))
              const { door } = at
              if (door === undefined)
                return Effect.fail(
                  new Refused({
                    message:
                      "This machine is reached through its relay alone: Banda keeps ssh settings only for a machine with a door.",
                  })
                )
              // One handed keeps its ssh settings in a row of the file, by
              // its door, found by the host key it proves there; its
              // pairing stays this machine's engine's.
              return written(
                {
                  name,
                  door,
                  banda: to.banda,
                  ...(to.ssh ? { ssh: to.ssh } : {}),
                },
                at.hostKey
              )
            }),
          remove: (name, unhand, hostKey) =>
            Effect.gen(function* () {
              const now = handedOf(name)?.hostKey
              // The file's row by that name, unless the row shown was
              // handed another machine's key.
              const file =
                inFile(name) && (hostKey === undefined || hostKey === now)
              const by = hostKey ?? now
              if (!file && by === undefined)
                return yield* new Refused({
                  message: "This machine is not in your list any more.",
                })
              if (file) yield* takenOut(name)
              if (by !== undefined) yield* unhand(by)
            }),
          test: (ssh, banda) =>
            Effect.gen(function* () {
              yield* takes(ssh, banda)
              const tried = yield* engine.bySsh.test({
                ssh,
                ...(banda !== undefined && { banda }),
              })
              return tried.state === "found"
                ? { ...tried, own: yield* own }
                : tried
            }),
          install: (ssh, told) =>
            Effect.gen(function* () {
              yield* takes(ssh)
              let said = 0
              const last = yield* engine.bySsh.install(ssh).pipe(
                Stream.tap(({ lines }) =>
                  Effect.sync(() => {
                    for (const line of lines.slice(said)) told(line)
                    said = lines.length
                  })
                ),
                Stream.takeUntil(({ ended }) => ended !== undefined),
                Stream.runLast
              )
              const ended = Option.getOrUndefined(last)?.ended
              if (ended?.state === "installed")
                return { version: ended.version, path: ended.path }
              return yield* new Refused({
                message:
                  ended?.why ??
                  "Banda on this machine restarted meanwhile. Try again.",
              })
            }),
          cancelInstall: (ssh) => engine.bySsh.cancelInstall(ssh),
          stop: (name, force) =>
            Effect.gen(function* () {
              const host = reached.get(name)?.entry
              if (!host) return yield* noHost(name)
              // Only ssh stops and starts an engine there.
              if (host.ssh === undefined)
                return yield* new Refused({
                  message: `${name} is reached at its door alone: add its ssh address to stop Banda there.`,
                })
              const done = yield* engine.bySsh.stop({ name, force })
              if (done === "stopped") yield* lock.withPermit(hold(host))
              return done
            }),
          suggestions: Effect.sync(() => {
            const read = textOf(sshConfig)
            return "why" in read
              ? []
              : suggestionsOf(
                  read.text,
                  [...reached.values()].map(({ entry }) => entry)
                )
          }),
        }
      })
    )
}

/** Refused where `ssh` is no address Banda takes, or `banda` no path. */
const takes = (ssh: string, banda?: string) => {
  const message = addressRefusal(ssh, banda)
  return message ? Effect.fail(new Refused({ message })) : Effect.void
}

const noHost = (name: string) => new Refused({ message: noHostWords(name) })

/** Each time something may have changed `file`, as its folder's watch
 * says: a write, a rename over it, its removal; and once as the watch
 * begins, so a change since the first read is seen too. The folder is
 * made when it is not there, so a file made later is seen. A folder that
 * cannot be watched leaves the file as it was read, and says so; a watch
 * that fails later ends the stream with its error. */
const changesOf = (file: string) =>
  Stream.callback<void, Error>((queue) => {
    const folder = dirname(file)
    const name = basename(file)
    const changed = () => Queue.offerUnsafe(queue, undefined)
    return Effect.acquireRelease(
      Effect.try(() => {
        mkdirSync(folder, { recursive: true })
        const watcher = watch(folder, { persistent: false }, (_, which) => {
          if (which === null || which === name) changed()
        }).on("error", (error) =>
          Queue.failCauseUnsafe(queue, Cause.fail(error))
        )
        changed()
        return watcher
      }),
      (watcher) => Effect.sync(() => watcher.close())
    ).pipe(
      Effect.catch((error) =>
        Console.error(
          `banda: ${file}: Banda does not see it change (${String(error.cause)}); restart Banda after a change`
        )
      )
    )
  })

/** How long the first answer through a relay may take: the engine dials
 * the machine first. */
export const RELAY_WAIT = 15_000

/** A door's line: the name its machine says, and its host key. */
export const BANDA_LINE = /^Banda on (.{1,64}) · ([\w-]{43})\s*$/u

/** What answers at `address` within `within` ms: a door, by the line it
 * says; else, where `relay` asks it, an iroh relay, well at `/healthz`
 * as relay.banda.so is (ADR 0177, decision 5), told by what answers and
 * never by a door's not answering. Both are asked at once. */
export const answering = (address: string, relay: boolean, within: number) =>
  Effect.map(
    Effect.all(
      [
        isDoor(address) ? lineAt(address, within) : Effect.succeed(undefined),
        relay && RELAY.test(address)
          ? lineAt(address, within, "/healthz")
          : Effect.succeed(undefined),
      ],
      { concurrency: "unbounded" }
    ),
    ([line, health]) => ({
      line,
      relayed: !BANDA_LINE.test(line ?? "") && isWell(health),
    })
  )

/** Whether `health` is an iroh relay's word that it is well. */
const isWell = (health: string | undefined) => {
  try {
    return (JSON.parse(health ?? "") as { status?: unknown }).status === "ok"
  } catch {
    return false
  }
}

/** The host of each of `sockets` at another machine's door, with its
 * port where it has one, once, sorted: an engine through this machine's
 * loopback is at none. */
export function doorHosts(sockets: readonly (string | undefined)[]): string[] {
  const hosts = sockets.flatMap((url) =>
    url?.startsWith("wss://") && URL.canParse(url) ? [new URL(url).host] : []
  )
  return [...new Set(hosts)].sort()
}
