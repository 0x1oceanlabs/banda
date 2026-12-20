/**
 * The devices that ask at a machine's door to be paired, as a window
 * that is the Person there hears them and answers (ADR 0124, decision 3;
 * SE5): on this machine and on each other the window reaches. Allowed
 * on the machine it asked, a device is paired on the others by its key,
 * which that machine says once it paired it, so one gesture lets it in
 * at every door the window reaches.
 */
import { type Engine, Refused } from "@banda/contract"
import type {
  Ask,
  DeviceKind,
  Listed,
  Machine,
  PairedDevice,
} from "@banda/contract/network"
import { problem, short } from "@banda/ui/lib/words"
import { share } from "./network"

/** A machine a window reaches: its engine, what the window calls it,
 * "arc" or "this Mac", and its key in `hosts.toml`, none for this one. */
export type Reached = { engine: Engine; name: string; host?: string }

/** A device that asks, and the machine whose door it asks at. */
export type Asked = { ask: Ask; at: Reached }

/** Hands `heard` the devices that ask at `engine`'s door now, and again
 * as that changes; none once its engine ends the stream, as one from
 * before pairing by code refuses it. Returns how to stop. */
export const hearAsking = (
  engine: Engine,
  heard: (asking: readonly Ask[]) => void
): (() => void) =>
  engine.stream(undefined, "network.asking", {}, heard, () => heard([]))

/**
 * Allows the device that asks at the machine `at` with `code`, then pairs
 * it on each of `others` by the key it proved there, and hands it, on
 * each machine it joined, the others it joined: their names, host keys
 * and doors, so the browser it is reaches them all from the one whose
 * door it opened. A machine that serves its door nowhere is handed to
 * none. Says the device, and the machines of `others` that did not pair
 * it: it asks at each of those again.
 */
export async function allow(
  at: Reached,
  code: string,
  others: readonly Reached[] = []
): Promise<{ device: PairedDevice; missed: string[] }> {
  const device = await at.engine.command("network.allow", { code })
  return { device, missed: await spread(at, device, others) }
}

/**
 * Pairs `device`, which the machine `at` let in, on each of `others` by
 * the key it proved there, and hands it, on each machine it joined, the
 * others it joined (`hand`), as Allow does and as an invitation's join
 * does (ADR 0152, decision 6). Says the machines of `others` that did
 * not pair it: it asks at each of those again. The machines of its
 * network have it by the log first (`share`), as the device that one
 * says, and pairing it there again changes nothing.
 */
export async function spread(
  at: Reached,
  device: PairedDevice,
  others: readonly Reached[]
): Promise<string[]> {
  await share(
    at.engine,
    others.map(({ engine }) => engine)
  )
  // The Person allowed it: one removed on another comes back (#4646).
  const { refused } = await pairOn([{ machine: at, device }], others, true)
  return refused.map(({ machine }) => machine.name)
}

/** A device as a machine paired it. */
type On = { machine: Reached; device: PairedDevice }
/** A machine that refused, with its words. */
type RefusedOn = { machine: Reached; why: string }

/**
 * Pairs the device of `on`, paired on the machines `on` names, on each
 * of `into` by the key it proved, and hands it, on each machine it is
 * paired on now, the others (`hand`, by `doors` where given). Says where
 * it was paired anew, and where it was refused, in that machine's words.
 */
async function pairOn(
  on: readonly On[],
  into: readonly Reached[],
  again: boolean,
  doors?: Map<Reached, DoorOf | undefined>
): Promise<{ added: On[]; refused: RefusedOn[] }> {
  const { key, name, kind, origin } = on[0]!.device
  const paired = await Promise.allSettled(
    into.map(({ engine }) =>
      engine.command("network.add", { key, name, kind, origin, again })
    )
  )
  const added: On[] = []
  const refused: RefusedOn[] = []
  for (const [i, one] of paired.entries()) {
    const machine = into[i]!
    if (one.status === "fulfilled") added.push({ machine, device: one.value })
    else refused.push({ machine, why: problem(one.reason) })
  }
  if (added.length > 0) refused.push(...(await hand([...on, ...added], doors)))
  return { added, refused }
}

/** Where a machine is reached, for a device's list of machines: a
 * `Machine` but the device it is there. */
type DoorOf = Omit<Machine, "device">

/** Where `machine` is reached, as its list (`listed`) says its own host
 * key and door, for a device's list of machines; none where it serves
 * its door nowhere. */
const doorIn = (
  machine: Reached,
  { host_key, doors }: Pick<Listed, "host_key" | "doors">
): DoorOf | undefined => {
  const door = doors?.[0]
  return door === undefined ? undefined : { name: machine.name, host_key, door }
}

/** Where each machine of `machines` is reached; none for one that serves
 * its door nowhere, or does not answer. Each is asked once. */
async function doorsOf(
  machines: readonly Reached[]
): Promise<Map<Reached, DoorOf | undefined>> {
  const said = await Promise.all(
    machines.map(async (machine) => {
      try {
        const listed = await machine.engine.call("network.list", {})
        return [machine, doorIn(machine, listed)] as const
      } catch {
        return undefined
      }
    })
  )
  return new Map(said.filter((one) => one !== undefined))
}

/**
 * Hands a device, on each machine it `joined`, the others of them, which
 * that machine keeps beside what it was handed before (`network.hand`).
 * `doors` is where each machine is reached, asked of `joined` when not
 * given; one that says no door, or does not answer, is handed to none.
 * One that does not take the list, as an engine from before it, keeps
 * none, and the device reaches it alone there. Says each that refused it
 * in its words, as one past the most a device is handed.
 */
async function hand(
  joined: readonly On[],
  doors?: Map<Reached, DoorOf | undefined>
): Promise<RefusedOn[]> {
  const where = doors ?? (await doorsOf(joined.map(({ machine }) => machine)))
  const known = joined.flatMap(({ machine, device }): Machine[] => {
    const at = where.get(machine)
    return at ? [{ ...at, device: device.id }] : []
  })
  const handed = await Promise.allSettled(
    joined.map(({ machine, device }) =>
      machine.engine.command("network.hand", {
        device: device.id,
        // The others: in one network it is the same device on each.
        machines: known.filter(
          (one) => one.host_key !== where.get(machine)?.host_key
        ),
      })
    )
  )
  // Past the most a device is handed, the machine says so in its words.
  return joined.flatMap(({ machine }, i) => {
    const one = handed[i]!
    return one.status === "rejected" &&
      refusedCall(machine.engine, one.reason) &&
      one.reason.refusal.code === "conflict"
      ? [{ machine, why: problem(one.reason) }]
      : []
  })
}

/** How long the machine that joined a network has to answer again, its
 * sessions ended as it joined: through a relay it takes seconds (#4523). */
const REJOINS_WITHIN = 30_000

/** How long between two asks of a machine that has not answered again. */
const ASKS_AGAIN_AFTER = 1500

/** What `bringIn` did: the devices it let in on the machine joined, by
 * name; that machine's own window let in on the others, by its name
 * there; the machines that did not answer; those that answered but let
 * only an admin there see their devices (`network.list`), as for this
 * device a member's there, where it lets nothing in; and those that
 * refused, each with its words. */
export type Brought = {
  brought: string[]
  sent: string[]
  missed: string[]
  adminOnly: string[]
  refused: string[]
}

/**
 * Lets the Person's devices in on the machine `x` this window joined, and
 * x's on the others. x and the first of `others`, this machine, become
 * one network, as this machine's engine makes them (`network.unite`; ADR
 * 0164): each has every device of the other from then on, one someone
 * else paired on x too, and the rest of that network learns it as its
 * machines meet. What follows is for a machine from before
 * the network, or two that stay two (ADR 0152, decision 6), as Allow on
 * every machine does for one device:
 *
 * - each paired on one of `others` and not on x, as a phone, a browser
 *   or another machine's window, is paired on x by the key it proved;
 * - x's own window (`here` there) is paired on each of `others` that
 *   lacks it. Nothing else of x goes out: a device someone else paired
 *   there is not the Person's to spread. Which device is the Person's is
 *   a guess until the Person key (ADR 0083, decision 6).
 *
 * Each so let in is handed, on every machine of these where it is
 * paired, the others (`hand`). Between `others` nothing changes: a device
 * the Person let in on one alone stays so. A machine of `others` that is
 * away is named, and nothing is let in there.
 */
export async function bringIn(
  x: Reached,
  others: readonly Reached[]
): Promise<Brought> {
  const all = [x, ...others]
  const done: Brought = {
    brought: [],
    sent: [],
    missed: [],
    adminOnly: [],
    refused: [],
  }
  const list = (machines: readonly Reached[] = all) =>
    Promise.allSettled(
      machines.map(({ engine }) => engine.call("network.list", {}))
    )
  let listed = await list()
  // One network first: what each had before says what it gained.
  const [ofX, ofHome] = listed
  const home = others[0]
  let united = false
  const keys = (of: PromiseSettledResult<Listed> | undefined) =>
    of?.status === "fulfilled" ? of.value.devices.map((one) => one.key) : []
  const [hadX, hadHome] = [new Set(keys(ofX)), new Set(keys(ofHome))]
  if (home && ofX?.status === "fulfilled" && ofHome?.status === "fulfilled") {
    // This machine's engine makes them one, and says where it stopped:
    // the network's machines meet, so the rest of it learns by itself.
    const made = await home.engine
      .command("network.unite", {
        host_key: ofX.value.host_key,
        name: x.name,
        here: home.name,
      })
      .catch((error: unknown) => ({ united: false, why: problem(error) }))
    united = made.united
    if (made.why) done.refused.push(made.why)
    // Each may be another device there now, and the machine that joined
    // ends the sessions it had: it is asked again a moment after, until
    // it answers or its time is up. Each ask is sent `once`, which fails
    // while it is away, and is cut at the end of its time all the same.
    if (united) {
      const until = Date.now() + REJOINS_WITHIN
      const askX = async () => {
        let ends: ReturnType<typeof setTimeout> | undefined
        const late = new Promise<never>((_, no) => {
          const left = Math.max(0, until - Date.now())
          ends = setTimeout(() => no(new Error("It did not answer.")), left)
        })
        const asked = x.engine.call("network.list", {}, { once: true })
        try {
          return {
            status: "fulfilled",
            value: await Promise.race([asked, late]),
          } as const
        } catch (reason) {
          return { status: "rejected", reason } as const
        } finally {
          clearTimeout(ends)
        }
      }
      let one: PromiseSettledResult<Listed> = await askX()
      while (
        one.status === "rejected" &&
        !refusedCall(x.engine, one.reason) &&
        Date.now() + ASKS_AGAIN_AFTER < until
      ) {
        await new Promise((done) => setTimeout(done, ASKS_AGAIN_AFTER))
        one = await askX()
      }
      // The others, once it settled: what they learned of it meanwhile.
      listed = [one, ...(await list(others))]
    } else if (made.why) listed = await list()
  }
  // Where each machine that answered is reached, and each device by its
  // key with where it is paired.
  const doors = new Map<Reached, DoorOf | undefined>()
  const by = new Map<string, On[]>()
  for (const [i, one] of listed.entries()) {
    const machine = all[i]!
    if (one.status !== "fulfilled") {
      // A call refused on an open connection is the engine's answer
      // there: what this device may see there, the engine says, never
      // the page. This window's own machine is never named apart.
      const { reason } = one
      if (!refusedCall(machine.engine, reason)) done.missed.push(machine.name)
      else if (reason.refusal.code === "forbidden" && machine !== home)
        done.adminOnly.push(machine.name)
      else done.refused.push(`${machine.name}: ${problem(reason)}`)
      continue
    }
    doors.set(machine, doorIn(machine, one.value))
    for (const device of one.value.devices)
      by.set(device.key, [...(by.get(device.key) ?? []), { machine, device }])
  }
  // One network: every device on both is handed the doors anew, as the
  // device the network says it is, and what each side gained is said.
  const both = [...by.entries()].filter(
    ([, on]) =>
      united &&
      on.some((one) => one.machine === x) &&
      on.some((one) => one.machine === home)
  )
  for (const handed of await Promise.all(both.map(([, on]) => hand(on, doors))))
    for (const { machine, why } of handed)
      done.refused.push(`${machine.name}: ${why}`)
  for (const [key, on] of both)
    if (hadX.has(key) !== hadHome.has(key))
      (hadX.has(key) ? done.sent : done.brought).push(on[0]!.device.name)
  const moves = [...by.values()].flatMap((on) => {
    const onX = on.find((one) => one.machine === x)
    if (onX && !onX.device.here) return []
    const into = (onX ? others : [x]).filter(
      (machine) =>
        doors.has(machine) && on.every((one) => one.machine !== machine)
    )
    return into.length > 0 ? [{ on, into, out: onX !== undefined }] : []
  })
  // Each device apart: none waits for another's.
  const made = await Promise.all(
    // The machine brought in is the Person's gesture, its own window with
    // it; a device of the others stays removed where it was (#4646).
    moves.map(({ on, into, out }) => pairOn(on, into, out, doors))
  )
  for (const [i, { on, out }] of moves.entries()) {
    const { added, refused } = made[i]!
    for (const { machine, why } of refused)
      done.refused.push(`${machine.name}: ${why}`)
    const said = out ? done.sent : done.brought
    if (added.length > 0 && !said.includes(on[0]!.device.name))
      said.push(on[0]!.device.name)
  }
  return done
}

/** Whether `reason` is the engine's refusal of the call itself, on a
 * connection it opened: not its door refusing the connection (an
 * unpaired device, a key that does not fit), which is no answer. */
const refusedCall = (engine: Engine, reason: unknown): reason is Refused =>
  reason instanceof Refused && engine.status.state !== "refused"

/** Machines as one reads them in a row, as every list of names is. */
export { named } from "@banda/ui/lib/words"

export const KINDS: Record<DeviceKind, string> = {
  desktop: "Desktop",
  browser: "Browser",
  phone: "Phone",
  cli: "CLI",
}

/**
 * What a window says of a device that asks, under its code: its kind,
 * when it asked, and the address of the page that asks, which is all
 * that tells the Person's own browser from another page that reached the
 * door: "Browser · asked now · from arc.example.ts.net".
 */
export function askedWords({ kind, asked_at, origin }: Ask, now: number) {
  const ago = short(asked_at, now)
  return [
    KINDS[kind],
    ago === "now" ? "asked now" : `asked ${ago} ago`,
    origin === undefined ? "not from a page" : `from ${addressOf(origin)}`,
  ].join(" · ")
}

/** An origin's host, and its port where it has one; as it is, where it
 * is no address. */
export function addressOf(origin: string): string {
  try {
    return new URL(origin).host || origin
  } catch {
    return origin
  }
}
