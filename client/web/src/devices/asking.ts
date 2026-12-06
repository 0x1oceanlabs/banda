/**
 * The devices that ask at a machine's door to be paired, as a window
 * that is the Person there hears them and answers (ADR 0124, decision 3;
 * SE5): on this machine and on each other the window reaches. Allowed
 * on the machine it asked, a device is paired on the others by its key,
 * which that machine says once it paired it, so one gesture lets it in
 * at every door the window reaches.
 */
import type { Engine } from "@banda/contract"
import type {
  Ask,
  DeviceKind,
  Machine,
  PairedDevice,
} from "@banda/contract/devices"
import { short } from "@banda/ui/lib/words"

/** A machine a window reaches: its engine, and what the window calls
 * it, "arc" or "this Mac". */
export type Reached = { engine: Engine; name: string }

/** A device that asks, and the machine whose door it asks at. */
export type Asked = { ask: Ask; at: Reached }

/** Hands `heard` the devices that ask at `engine`'s door now, and again
 * as that changes; none once its engine ends the stream, as one from
 * before pairing by code refuses it. Returns how to stop. */
export const hearAsking = (
  engine: Engine,
  heard: (asking: readonly Ask[]) => void
): (() => void) =>
  engine.stream(undefined, "devices.asking", {}, heard, () => heard([]))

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
  const device = await at.engine.command("devices.allow", { code })
  return { device, missed: await spread(at, device, others) }
}

/**
 * Pairs `device`, which the machine `at` let in, on each of `others` by
 * the key it proved there, and hands it, on each machine it joined, the
 * others it joined (`hand`), as Allow does and as an invitation's join
 * does (ADR 0152, decision 6). Says the machines of `others` that did
 * not pair it: it asks at each of those again.
 */
export async function spread(
  at: Reached,
  device: PairedDevice,
  others: readonly Reached[]
): Promise<string[]> {
  const { key, name, kind, origin } = device
  const paired = await Promise.allSettled(
    others.map(({ engine }) =>
      engine.command("devices.add", { key, name, kind, origin })
    )
  )
  const joined = [
    { machine: at, device },
    ...others.flatMap((machine, i) => {
      const one = paired[i]!
      return one.status === "fulfilled" ? [{ machine, device: one.value }] : []
    }),
  ]
  if (joined.length > 1) await hand(joined)
  return others
    .filter((_, i) => paired[i]!.status === "rejected")
    .map(({ name }) => name)
}

/** Where a machine is reached, for a device's list of machines: a
 * `Machine` but the device it is there. */
type DoorOf = Omit<Machine, "device">

/** Where each machine of `machines` is reached, as it says its own host
 * key and door; none for one that serves its door nowhere, or does not
 * answer. Each is asked once. */
async function doorsOf(
  machines: readonly Reached[]
): Promise<Map<Reached, DoorOf>> {
  const said = await Promise.all(
    machines.map(async (machine) => {
      try {
        const { host_key, doors } = await machine.engine.call(
          "devices.list",
          {}
        )
        const door = doors?.[0]
        if (door === undefined) return undefined
        const at: DoorOf = { name: machine.name, host_key, door }
        return [machine, at] as const
      } catch {
        return undefined
      }
    })
  )
  return new Map(said.filter((one) => one !== undefined))
}

/** Hands a device, on each machine it `joined`, the others of them,
 * beside what it was handed before, which stays: by `doors`, where each
 * is reached, or as each says. One that says no door, or does not
 * answer, is left out; one that does not take the list, as an engine
 * from before it, keeps none, and the device reaches it alone there. */
async function hand(
  joined: readonly { machine: Reached; device: PairedDevice }[],
  doors?: Map<Reached, DoorOf>
): Promise<void> {
  const where = doors ?? (await doorsOf(joined.map(({ machine }) => machine)))
  const known = joined.flatMap(({ machine, device }): Machine[] => {
    const at = where.get(machine)
    return at ? [{ ...at, device: device.id }] : []
  })
  await Promise.allSettled(
    joined.map(({ machine, device }) => {
      const others = known.filter((one) => one.device !== device.id)
      // What it was handed before stays, but where it is now another.
      const before = (device.machines ?? []).filter((one) =>
        others.every((other) => other.host_key !== one.host_key)
      )
      return machine.engine.command("devices.hand", {
        device: device.id,
        machines: [...before, ...others],
      })
    })
  )
}

/**
 * Lets the Person's devices in on the machine `x` this window joined, and
 * x's own on the others (ADR 0152, decision 6), as Allow on every machine
 * does for one device:
 *
 * - each paired on one of `others` and not on x, as a phone, a browser
 *   or another machine's window, is paired on x by the key it proved;
 * - each paired on x and on none of `others`, as x's own window, is
 *   paired on each of them.
 *
 * Each so let in is handed, on every machine of these where it is
 * paired, the others. Between `others` nothing changes: a device the
 * Person let in on one alone stays so. Says the devices let in, by
 * name, and the machines that did not answer.
 */
export async function bringIn(
  x: Reached,
  others: readonly Reached[]
): Promise<{ brought: string[]; missed: string[] }> {
  const all = [x, ...others]
  const listed = await Promise.allSettled(
    all.map(({ engine }) => engine.call("devices.list", {}))
  )
  const answered = all.filter((_, i) => listed[i]!.status === "fulfilled")
  const missed = all
    .filter((machine) => !answered.includes(machine))
    .map(({ name }) => name)
  // Each device by its key, with where it is paired.
  const by = new Map<string, { machine: Reached; device: PairedDevice }[]>()
  listed.forEach((one, i) => {
    if (one.status !== "fulfilled") return
    for (const device of one.value.devices)
      by.set(device.key, [
        ...(by.get(device.key) ?? []),
        { machine: all[i]!, device },
      ])
  })
  const doors = await doorsOf(answered)
  const brought: string[] = []
  for (const on of by.values()) {
    const there = (machine: Reached) =>
      on.some((one) => one.machine === machine)
    const elsewhere = others.filter(there)
    const to = there(x)
      ? elsewhere.length === 0
        ? others
        : []
      : elsewhere.length > 0
        ? [x]
        : []
    const into = to.filter((machine) => answered.includes(machine))
    if (into.length === 0) continue
    const { key, name, kind, origin } = on[0]!.device
    const paired = await Promise.allSettled(
      into.map(({ engine }) =>
        engine.command("devices.add", { key, name, kind, origin })
      )
    )
    const added = into.flatMap((machine, i) => {
      const one = paired[i]!
      return one.status === "fulfilled" ? [{ machine, device: one.value }] : []
    })
    for (const [i, machine] of into.entries())
      if (paired[i]!.status === "rejected" && !missed.includes(machine.name))
        missed.push(machine.name)
    if (added.length === 0) continue
    brought.push(name)
    await hand([...on, ...added], doors)
  }
  return { brought, missed }
}

const LIST = new Intl.ListFormat("en-GB", { type: "conjunction" })

/** Machines as one reads them in a row: "arc, devbox and this Mac". */
export const named = (names: readonly string[]): string => LIST.format(names)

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
