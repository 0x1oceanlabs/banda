/**
 * The host keys the machines of `hosts.toml` proved to this device, each
 * with the address of the one that said it, in `host-keys.json`: whether
 * a host may be held to one, and whose an address is now.
 */
import { readFileSync } from "node:fs"
import { writeWhole } from "@banda/desktop-kit"
import { Console, Effect } from "effect"
import type { Door, Listed, Run } from "./routes"

type Goes = Pick<Listed, "name" | "ssh" | "door" | "relay">

/** What a host goes by but for ssh: its door, or its name where it has
 * none, as one joined through its relay. */
const ownWhereOf = (host: Goes) => host.door ?? host.name

/** What a host's proved host key is kept by (`host-keys.json`): its ssh
 * address, or what it goes by with none. */
export const whereOf = (host: Goes) => host.ssh ?? ownWhereOf(host)

/** All that a host's key may be kept by: one proved at its door or
 * through its relay stays there as the row is given an ssh address. */
export const wheresOf = ({ name, ssh, door, relay }: Goes): string[] =>
  [ssh, door, relay === undefined ? undefined : name].filter(
    (at) => at !== undefined
  )

/** Whether a key kept by `at` is the machine of row `one`: with an ssh
 * address that proved a key (`last`), that address alone says which. */
export const isKeptBy = (
  one: Goes,
  at: string,
  last: Record<string, string>
) =>
  one.ssh !== undefined && last[one.ssh] !== undefined
    ? one.ssh === at
    : wheresOf(one).includes(at)

/**
 * Whether `host` may be held to `hostKey`, which its engine said over
 * ssh: no other machine of `hosts.toml` said it first. A machine is
 * believed about its own key, as ssh reached it; but this device has one
 * key at every door, so a machine that named another's host key could
 * carry the page's hello on to that door, and be let in there as this
 * device. Each key is kept with the address that said it, in a file, as
 * ssh keeps `known_hosts`, so a machine cannot take another's between
 * runs; one taken out of `hosts.toml` frees its key. A machine refused
 * here is not reached, and the log says so. A machine this device was
 * handed claims no new key: its own machine's record says it, and a host
 * of `hosts.toml` that proves the same is that machine (`run.claimed`).
 * Where another machine proved its address last, it is kept there as the
 * one there now (`provedLast`).
 */
export const provedBy = (host: Listed, hostKey: string, run: Run) =>
  Effect.gen(function* () {
    const kept = provedKept(run)
    const at = whereOf(host)
    const lasts = provedLast(kept)
    const last = lasts[at]
    if (last === hostKey) return true
    const by = kept[hostKey]
    const elsewhere =
      by !== undefined &&
      by !== at &&
      (yield* run.reached).some(
        (one) => one.name !== host.name && isKeptBy(one, by, lasts)
      )
    if (host.handed?.hostKey === hostKey && (last === undefined || elsewhere))
      return true
    if (elsewhere) {
      yield* Console.error(
        `banda: ${host.name} says the host key that ${by} proved; it is not held to it, and is not reached`
      )
      return false
    }
    yield* provedAt(at, hostKey, run)
    yield* run.claimed(hostKey)
    return true
  }).pipe(Effect.orElseSucceed(() => false))

/** Keeps `hostKey` for the address `at`, the last proved there: one that
 * came back to it too. */
const provedAt = (at: string, hostKey: string, run: Run) =>
  Effect.suspend(() => {
    const kept = provedKept(run)
    delete kept[hostKey]
    kept[hostKey] = at
    return keepProved(run, kept)
  })

/** Keeps `hostKey` for row `host`, whose machine an invitation showed,
 * by what it goes by but for ssh, which proved nothing; not where one of
 * its addresses proved it last already. */
export const provedIn = (host: Goes, hostKey: string, run: Run) =>
  Effect.suspend(() => {
    const last = provedLast(provedKept(run))
    return wheresOf(host).some((at) => last[at] === hostKey)
      ? Effect.void
      : provedAt(ownWhereOf(host), hostKey, run)
  })

/** The host key each address proved last: `host-keys.json` keeps those of
 * the machines there before it too, in the order they were proved. */
export const provedLast = (
  kept: Record<string, string>
): Record<string, string> =>
  Object.fromEntries(Object.entries(kept).map(([key, at]) => [at, key]))

/** The host key of the machine an invitation renews `host` for, handed as
 * `at` says, with the keys `kept`: the one its ssh address proved last,
 * else what it was handed with, else the one its door or its name did. */
export const hostKeyOf = (
  host: Listed,
  at: Door | undefined,
  kept: Record<string, string>
): string | undefined => {
  const last = provedLast(kept)
  return (
    (host.ssh === undefined ? undefined : last[host.ssh]) ??
    at?.hostKey ??
    last[ownWhereOf(host)]
  )
}

/** Whether `door` is where another machine than `hostKey`'s was handed. */
export const isAnothersDoor = (
  door: string | undefined,
  hostKey: string,
  handed: readonly Listed[]
) =>
  door !== undefined &&
  handed.some((one) => one.door === door && one.handed?.hostKey !== hostKey)

/** Row `was` is `made` now, by another ssh address or by none any more.
 * What another machine proved at the new one before is forgotten: it is
 * to prove which machine it is (#5194); not where that is a name or an
 * address a row goes by already, this one too. By ssh no more, the key
 * its address proved last goes along to what it goes by from now on, but
 * where that is another machine's, by its proof or as `handed`. */
export const provedAlong = (
  was: Listed | undefined,
  made: Listed,
  handed: readonly Listed[],
  run: Run
) =>
  Effect.gen(function* () {
    if (!was || made.ssh === was.ssh) return
    const kept = provedKept(run)
    const { ssh } = made
    if (ssh !== undefined) {
      const rows = yield* run.reached
      const before = Object.keys(kept).filter((key) => kept[key] === ssh)
      if (!before.length || rows.some((one) => wheresOf(one).includes(ssh)))
        return
      for (const key of before) delete kept[key]
      return yield* keepProved(run, kept)
    }
    const last = provedLast(kept)
    const hostKey = last[was.ssh!]
    const at = ownWhereOf(made)
    if (
      hostKey !== undefined &&
      last[at] === undefined &&
      !isAnothersDoor(made.door, hostKey, handed)
    )
      yield* provedAt(at, hostKey, run)
  })

/** Takes back what `provedBy` kept of `hostKey` for `host`, as what it
 * was kept for was not done. */
export const unproved = (host: Listed, hostKey: string, run: Run) =>
  Effect.suspend(() => {
    const kept = provedKept(run)
    if (kept[hostKey] !== whereOf(host)) return Effect.void
    delete kept[hostKey]
    return keepProved(run, kept)
  })

/** Writes the host keys `kept` to `host-keys.json`, whole; with no file,
 * they are this run's own already (`provedKept`). One not written is
 * said, and the run goes on: a go proves it again. */
const keepProved = (run: Run, kept: Record<string, string>) =>
  run.proved === undefined
    ? Effect.void
    : Effect.try(() =>
        writeWhole(run.proved!, `${JSON.stringify(kept, null, 2)}\n`, 0o600)
      ).pipe(
        Effect.catch((error) =>
          Console.error(
            `banda: ${run.proved} cannot be written: ${String(error)}`
          )
        )
      )

/** The host keys kept, each with the address of the machine that said
 * it: `host-keys.json`, or this run's own with no file. One that does not
 * read is none. */
export const provedKept = (run: Run): Record<string, string> => {
  if (run.proved === undefined) return run.provedHere
  try {
    const kept: unknown = JSON.parse(readFileSync(run.proved, "utf8"))
    return typeof kept === "object" && kept !== null
      ? Object.fromEntries(
          Object.entries(kept).filter(
            (one): one is [string, string] => typeof one[1] === "string"
          )
        )
      : {}
  } catch {
    return {}
  }
}
