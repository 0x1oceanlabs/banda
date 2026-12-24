/**
 * The devices a machine paired, as Settings → Devices lists and removes
 * them (ADR 0124, decisions 3 and 4; SE5). A device is one key: removed
 * from every machine, it is found on each by that key, as each machine
 * keeps it under an ID of its own.
 */
import { type Engine, lacks, notDone, Refused } from "@banda/contract"
import type { Listed, PairedDevice } from "@banda/contract/network"
import { short } from "@banda/ui/lib/words"
import { addressOf, KINDS, named, type Reached } from "./asking"
import { share } from "./network"

/** A machine's devices, as it says them to the caller. */
export type Seen = Pick<Listed, "devices" | "pushed" | "invited" | "guests"> &
  Partial<
    Pick<
      Listed,
      | "doors"
      | "relay"
      | "calling"
      | "removable"
      | "recovery"
      | "makes_recovery"
    >
  > & {
    /** Only the caller's own: every Person's it says an admin alone. */
    own: boolean
  }

/**
 * The devices `engine`'s machine says the caller: every one to who may
 * administer it, their own to another Person (#4060). One from before it
 * says them so refuses as it did.
 */
export async function devicesOf(engine: Engine): Promise<Seen> {
  try {
    return { ...(await engine.call("network.list", {})), own: false }
  } catch (error) {
    if (!(error instanceof Refused && error.refusal.code === "forbidden"))
      throw error
    const mine = await engine.call("network.mine", {}).catch((no: unknown) => {
      throw no instanceof Refused && lacks(no.refusal, "network.mine")
        ? error
        : no
    })
    return { ...mine, guests: [], own: true }
  }
}

/**
 * Removes the caller's own `device` from the machine `at` is on (#4060),
 * as one who is no admin there removes it. One that is gone already is
 * removed; one of another Person's is refused, as theirs to remove.
 */
export async function removeOwn(
  at: Engine,
  device: Pick<PairedDevice, "id">
): Promise<void> {
  const { removed } = await at.command("network.remove_own", {
    device: device.id,
  })
  // The engine's answer, in the words a refusal is said in.
  switch (removed) {
    case "removed":
    case "gone":
      return
    case "not_yours":
      throw new Refused({
        code: "forbidden",
        message:
          "This device is not yours: an admin of this machine removes it.",
      })
    case "this_device":
      throw new Refused({
        code: "conflict",
        message:
          "This is the device you are on: remove it from another of yours.",
      })
    default:
      return removed satisfies never
  }
}

/** A machine a removed device still reaches, by its name: one that did not
 * answer, or one that has it and refused, in its engine's words. */
export type Missed = { name: string; refused?: string }

/**
 * Removes `device` from the machine of `at`, then from each of `others`
 * that paired its key: the machines of its network take the removal by
 * the log (`share`; ADR 0164), and one of another, or from before it,
 * removes it by that key. Says the machines of `others` it still reaches.
 */
export async function remove(
  at: Engine,
  device: Pick<PairedDevice, "id" | "key">,
  others: readonly Reached[] = []
): Promise<{ missed: Missed[] }> {
  await at.command("network.remove", { device: device.id })
  await share(
    at,
    others.map(({ engine }) => engine)
  )
  const missed = await Promise.all(
    others.map(({ engine, name }) =>
      removeKey(engine, device.key).then(
        (refused) => (refused === undefined ? [] : [{ name, refused }]),
        () => [{ name }]
      )
    )
  )
  return { missed: missed.flat() }
}

/** Removes the device of `key` from the machine `at` is on, if it paired
 * it: why that one refused, if it did, in its words. */
async function removeKey(at: Engine, key: string): Promise<string | undefined> {
  const { devices } = await at.call("network.list", {})
  const theirs = devices.find((one) => one.key === key)
  if (!theirs) return undefined
  try {
    await at.command("network.remove", { device: theirs.id })
  } catch (error) {
    // Not one whose answer was lost, nor of the connection itself.
    if (
      !(error instanceof Refused) ||
      error.unsent ||
      notDone(error)?.outcome !== "refused"
    )
      throw error
    // Gone since it was listed, as by the network's log.
    return error.refusal.code === "not_found" ? undefined : error.message
  }
}

/** What the notice says of the machines `device` still reaches: how it is
 * removed from those that did not answer, and why each other refused, on
 * a line of its own. */
export function missedWords(
  device: string,
  missed: readonly Missed[]
): { title: string; description: string } {
  const names = (of: readonly Missed[]) => named(of.map(({ name }) => name))
  const away = missed.filter(({ refused }) => refused === undefined)
  const lines = missed.flatMap(({ name, refused }) =>
    refused === undefined
      ? []
      : [missed.length > 1 ? `${name}: ${refused}` : refused]
  )
  if (away.length > 0)
    lines.push(
      lines.length > 0
        ? `Remove it from ${names(away)} once this window reaches ${away.length > 1 ? "them" : "it"}.`
        : "Remove it there once this window reaches it."
    )
  return {
    title: `${device} still reaches ${names(missed)}`,
    description: lines.join("\n"),
  }
}

/**
 * What a row says under a device's name: its kind, then that it is this
 * machine's own window, or when it was added and the address of the page
 * it paired from: "Browser · added 2h ago · from arc.example.ts.net".
 */
export function pairedWords(
  { id, kind, here, added_at, origin, invited }: PairedDevice,
  now: number,
  /** The device whose invitation let it in, by its name, where the list
   * has it. */
  by?: string,
  /** The device the Person reads this on, where the machine says it. */
  calling?: string
): string {
  if (here) return `${KINDS[kind]} · this machine's window`
  const ago = short(added_at, now)
  // One that came in by an invitation was let in by nobody's Allow.
  const how = invited ? "invited" : "added"
  return [
    KINDS[kind],
    ...(id === calling ? ["this device"] : []),
    `${how} ${ago}${/^\d/.test(ago) ? " ago" : ""}${invited && by ? ` by ${by}` : ""}`,
    ...(origin === undefined ? [] : [`from ${addressOf(origin)}`]),
  ].join(" · ")
}
