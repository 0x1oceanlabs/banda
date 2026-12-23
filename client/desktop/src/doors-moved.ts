/**
 * The one move of what a window before 4c-2b of #3045 kept of each
 * machine, `host-doors.json`, to this machine's engine, whose record is
 * the only one from then on: done once, as main starts, and read only
 * until then for an ssh host's pairing (`wasOf`). It goes with the
 * Stables before 4b: the file stays on disk, written no more, for one
 * gone back to, and a later slice takes it and this module out (ADR
 * 0124 and ADR 0164, as built 2026-12-19): on 2026-12-30 or after, so a
 * machine that was off for a while updates past 0.5341 first (#2571).
 */
import { existsSync, readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import type { Machine, Was } from "@banda/contract/network"
import { type Refused, writeWhole } from "@banda/desktop-kit"
import { Console, Effect, Option } from "effect"
import { provedBy, provedKept, whereOf, wheresOf } from "./proved"
import { DEVICE, type Door, HOST_KEY, type Listed, type Run } from "./routes"

/** What a build before #3045's 4c-2b kept of a machine in
 * `host-doors.json`, under what its row goes by. */
type DoorWas = Door & { relay?: string }

/** The file that says the move of `host-doors.json` is done. */
const MOVED = "host-doors.moved"

/** `host-doors.json` as read, by its path: once a run, as it is written
 * no more. */
const readOnce = new Map<string, Record<string, DoorWas>>()

/** Whether `one` is a pairing as a build before 4c-2b wrote it. */
const isDoorWas = (one: unknown): one is DoorWas => {
  if (typeof one !== "object" || one === null) return false
  const { hostKey, device, door, relay } = one as Record<string, unknown>
  return (
    typeof hostKey === "string" &&
    HOST_KEY.test(hostKey) &&
    typeof device === "string" &&
    DEVICE.test(device) &&
    [door, relay].every(
      (road) => road === undefined || typeof road === "string"
    )
  )
}

/** What a build before 4c-2b kept in `host-doors.json`, read only, and
 * the file that says the move of it is done; none once it is, nor with
 * no file of host keys. One that is not a table of pairings, each a host
 * key and a device, is none, and said so as it is read. */
const doorsWas = (
  run: Run
): Effect.Effect<{ kept: Record<string, DoorWas>; done: string } | undefined> =>
  Effect.gen(function* () {
    if (run.proved === undefined) return undefined
    const dir = dirname(run.proved)
    const done = join(dir, MOVED)
    if (existsSync(done)) return undefined
    const file = join(dir, "host-doors.json")
    const once = readOnce.get(file)
    if (once) return { kept: once, done }
    let read: unknown = {}
    if (existsSync(file))
      try {
        read = JSON.parse(readFileSync(file, "utf8"))
      } catch {
        read = undefined
      }
    const fits =
      typeof read === "object" &&
      read !== null &&
      !Array.isArray(read) &&
      Object.values(read).every(isDoorWas)
    if (!fits)
      yield* Console.error(
        `banda: ${file} is not as Banda wrote it: the pairings there are not read`
      )
    const kept = fits ? (read as Record<string, DoorWas>) : {}
    readOnce.set(file, kept)
    return { kept, done }
  })

/** The pairing a build before 4c-2b kept of `row`: under what it goes
 * by, under its door, as it was joined there before it got an ssh
 * address, or under its name, as joined through its relay. */
const pairingOf = (kept: Record<string, DoorWas>, row: Listed) =>
  wheresOf(row)
    .map((at) => kept[at])
    .find((was) => was !== undefined)

/** What this device is at `host`'s machine, for this machine's engine to
 * bring it by ssh as: the ID handed it now, as its hold goes on through a
 * new one (`diffOf`), or until the move is done what a build before 4c-2b
 * kept, which an engine from before brought it as. */
export const wasOf = (
  host: Listed,
  run: Run
): Effect.Effect<Was | undefined> =>
  host.handed
    ? Effect.succeed({
        host_key: host.handed.hostKey,
        device:
          run.deviceAt(host.name, host.handed.hostKey) ?? host.handed.device,
      })
    : Effect.map(doorsWas(run), (read) => {
        const was = read && pairingOf(read.kept, host)
        return was && { host_key: was.hostKey, device: was.device }
      })

/**
 * Hands this machine's engine, once, each pairing main kept in
 * `host-doors.json` before 4c-2b of #3045 whose machine a row of `rows`
 * is, with its row's roads, and keeps its host key with its row in
 * `host-keys.json`: the engine's record is the only one from then on.
 *
 * A row with a door and no ssh the engine took goes from `hosts.toml`
 * once the engine handed it, as `hosts.handedNow` says in time. A row refused for good (removed by
 * the network, refused by the engine, or another's key here) is done
 * with and stays as it is; so is an ssh host's pairing with no road,
 * which the engine takes as it brings it (`wasOf`). Once every one is
 * done, `host-doors.moved` says so; a row the engine did not answer for,
 * or that stayed, is tried again at the next start. The file stays as it
 * was, for a Stable gone back to, and is written no more; so do the rows
 * reached through a relay alone, which such a Stable reaches by.
 */
export const moved = (
  rows: readonly Listed[],
  run: Run,
  hosts: {
    /** `hosts.toml`, as the log names it. */
    readonly file: string
    /** The host the machine of a host key is once this machine's engine
     * handed it, or none in time. */
    readonly handedNow: (
      hostKey: string
    ) => Effect.Effect<Option.Option<unknown>>
    /** Takes a host out of `hosts.toml`. */
    readonly takenOut: (name: string) => Effect.Effect<unknown, Refused>
  }
): Effect.Effect<void> =>
  Effect.gen(function* () {
    /** Takes row `name` out of the file once the engine handed it. */
    const leave = (name: string, hostKey: string) =>
      Effect.gen(function* () {
        if (Option.isNone(yield* hosts.handedNow(hostKey))) return false
        return yield* hosts.takenOut(name).pipe(
          Effect.as(true),
          Effect.catch((no) =>
            Console.error(
              `banda: ${hosts.file}: ${name} stays, as its engine holds it: ${no.message}`
            ).pipe(Effect.as(false))
          )
        )
      })
    const read = yield* doorsWas(run)
    if (!read) return
    let all = true
    for (const row of rows) {
      const was = pairingOf(read.kept, row)
      if (!was) continue
      const door = was.door ?? row.door
      const relay = row.relay ?? was.relay
      if (door === undefined && relay === undefined) continue
      // What was kept of it before proves nothing anew.
      const kept = provedKept(run)[was.hostKey] === whereOf(row)
      if (!kept && !(yield* provedBy(row, was.hostKey, run))) continue
      const machine: Machine = {
        name: row.name,
        host_key: was.hostKey,
        device: was.device,
        ...(door !== undefined && { door }),
        ...(relay !== undefined && { relay }),
      }
      const handed = yield* run.hand(machine).pipe(
        Effect.as<"took" | "refused" | "not">("took"),
        Effect.catch((no) =>
          Console.error(
            `banda: this machine's engine did not take ${row.name}: ${no.message}`
          ).pipe(
            Effect.as(
              no.code === "revoked" || no.code === "conflict"
                ? "refused"
                : "not"
            )
          )
        )
      )
      if (handed === "not") all = false
      else if (handed === "took" && row.ssh === undefined && row.door)
        all = (yield* leave(row.name, was.hostKey)) && all
    }
    if (!all) return
    try {
      writeWhole(
        read.done,
        "Moved to this machine's engine (#3045, 4c-2b).\n",
        0o600
      )
    } catch {
      // Tried again at the next start.
    }
  })
