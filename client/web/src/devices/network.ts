/**
 * The Person's network as a window carries it between the machines it
 * reaches (ADR 0164, decisions 3 to 5): each machine keeps the network's
 * signed log, and until the machines reach each other's doors themselves,
 * a window that reaches two hands one what the other has. A machine from
 * before the network takes none of it, and is paired by key as before.
 */
import { type Engine, Refused } from "@banda/contract"
import type { Listed } from "@banda/contract/network"
import { problem } from "@banda/ui/lib/words"
import { device } from "../boot"
import type { Reached } from "./asking"

/** The most characters a machine's name holds in the network's log. */
const NAME_MOST = 64

/** What a machine handed the log answered: it took it, as one of that
 * network; it keeps a log apart, of another network; or nothing. */
type Took = "took" | "apart" | undefined

/**
 * Hands each machine of `into` the network's log as `from` has it, and
 * `from` what each of its network answers, so a device let in or removed
 * on one is so on the others of its network at once. One that does not
 * answer, is of another network or is from before it takes nothing. Says
 * what each of `into` did with it, in their order.
 */
export async function share(
  from: Engine,
  into: readonly Engine[]
): Promise<Took[]> {
  let took: Took[] = into.map(() => undefined)
  if (into.length === 0) return took
  try {
    const entries = await from.call("network.log", {})
    // Another machine's word: only a log is handed on.
    if (!Array.isArray(entries)) return took
    const back = await Promise.allSettled(
      into.map((engine) => engine.command("network.take", { entries }))
    )
    // Each answers its whole log: one that begins as this one is of this
    // network, and only what `from` lacks of it goes back.
    const first = JSON.stringify(entries[0])
    const theirs = back.map((one) =>
      one.status === "fulfilled" && Array.isArray(one.value)
        ? one.value
        : undefined
    )
    took = theirs.map(
      (log) => log && (JSON.stringify(log[0]) === first ? "took" : "apart")
    )
    const had = new Set(entries.map((one) => JSON.stringify(one)))
    const news = theirs
      .flatMap((log, i) => (log && took[i] === "took" ? log : []))
      .filter((entry) => !had.has(JSON.stringify(entry)))
    if (news.length > 0)
      await from.command("network.take", { entries: [...entries, ...news] })
  } catch {
    // An engine from before the network: its devices pair by key.
  }
  return took
}

/**
 * Removes the machine of the host key `gone` from the network of
 * `home`'s machine, for good, as for one lost or stolen (ADR 0164,
 * decision 4): no machine of the network takes what it signs from then
 * on, and its key joins no more. Each other machine the window reaches
 * (`reach`, by its host key) is handed the removal, then the removed one
 * last, which lets go of the network and of its devices so, and of this
 * window's session with them. Says, by their names, the machines still
 * in the network that did not take it, which trust it until they do, and
 * whether the removed one heard. One removed already, as by a try whose
 * answer was lost, is handed on still.
 */
export async function expel(
  home: Engine,
  gone: string,
  reach: (hostKey: string) => Reached | undefined
): Promise<{ missed: string[]; heard: boolean }> {
  const { machines } = await home.call("network.list", {})
  try {
    await home.command("network.remove_machine", { host_key: gone })
  } catch (error) {
    if (!(error instanceof Refused && error.refusal.code === "not_found"))
      throw error
  }
  const others = machines
    .filter((one) => !one.here && one.host_key !== gone)
    .map((one) => ({ ...one, at: reach(one.host_key) }))
  const asked = others.flatMap((one) => (one.at ? [one.at.engine] : []))
  const took = new Map(
    (await share(home, asked)).map((did, i) => [asked[i], did])
  )
  const there = reach(gone)
  // Its answer is a log of its own, begun as it took the removal.
  const [left] = there ? await share(home, [there.engine]) : []
  return {
    missed: others
      .filter((one) => !one.at || took.get(one.at.engine) !== "took")
      .map((one) => one.at?.name ?? one.name ?? "A machine of your network"),
    heard: left === "apart",
  }
}

/** The host keys of the machines that sign for the network `listed`'s
 * machine is in; none for a machine from before the network. */
const members = (listed: Listed): string[] | undefined =>
  (listed.machines as Listed["machines"] | undefined)?.map(
    (one) => one.host_key
  )

/** Whether the machine of the host key `hostKey` signs for the network
 * `listed`'s machine is in, as another machine than that one. */
export const signsBeside = (listed: Listed, hostKey: string): boolean =>
  hostKey !== listed.host_key && (members(listed)?.includes(hostKey) ?? false)

/** The machines a window reaches beside one: those that sign for that
 * one's network, and those apart, of another network or from before it.
 * One that did not say in time is in neither: nothing is said of it. */
export type Besides = { inside: Reached[]; apart: Reached[] }

/** How long a machine has to say which it is, in ms: a dialog waits for
 * it. */
const SAYS_WITHIN = 3000

/**
 * Says which of `others` sign for the network `at`'s machine is in, as
 * each says its own host key and `at` its network's. One that does not
 * answer in time is left out, as is `at`'s own machine reached by
 * another name; all are apart where `at` does not answer.
 */
export async function besides(
  at: Reached,
  others: readonly Reached[]
): Promise<Besides> {
  const late = new Promise<never>((_, refuse) =>
    setTimeout(() => refuse(new Error("late")), SAYS_WITHIN)
  )
  const [home, ...theirs] = await Promise.allSettled(
    [at, ...others].map(({ engine }) =>
      Promise.race([engine.call("network.list", {}), late])
    )
  )
  if (home?.status !== "fulfilled") return { inside: [], apart: [...others] }
  const said: Besides = { inside: [], apart: [] }
  for (const [i, one] of theirs.entries()) {
    if (one.status !== "fulfilled") continue
    const { host_key } = one.value
    if (host_key === home.value.host_key) continue
    const signs = signsBeside(home.value, host_key)
    ;(signs ? said.inside : said.apart).push(others[i]!)
  }
  return said
}

/**
 * Makes the machine `x` and the machine `home` one network, where they
 * are two: the one that is alone in its network joins the other's, `x`
 * where both are (`network.admit` there, `network.join` here), and each
 * has the other's devices from then on. One admitted before that did not
 * join, as where its answer was lost, joins now. Says whether they are
 * one network now, and what went wrong, with the machine that said it;
 * nothing where one of them is from before the network.
 */
export async function unite(
  x: Reached & { listed: Listed },
  home: Reached & { listed: Listed }
): Promise<{ united: boolean; why?: string }> {
  const [ofX, ofHome] = [members(x.listed), members(home.listed)]
  if (ofX === undefined || ofHome === undefined) return { united: false }
  const [inHome, inX] = [
    ofHome.includes(x.listed.host_key),
    ofX.includes(home.listed.host_key),
  ]
  if (inHome && inX) {
    await share(home.engine, [x.engine])
    return { united: true }
  }
  // The one that admitted the other before takes it in; else the one
  // with other machines does, and this machine where neither has.
  const xTakes = !inHome && (inX || ofX.length > 1)
  const [into, joins] = xTakes ? [x, home] : [home, x]
  if (members(joins.listed)!.length > 1)
    return {
      united: false,
      why: `${x.name} and ${home.name} are each in a network with other machines. Remove one from its network first.`,
    }
  let [at, united] = [into.name, false]
  try {
    const entries = await into.engine.command("network.admit", {
      host_key: joins.listed.host_key,
      name: [...joins.name].slice(0, NAME_MOST).join(""),
    })
    at = joins.name
    const joined = await joins.engine.command("network.join", { entries })
    united = true
    at = into.name
    await into.engine.command("network.take", { entries: joined.entries })
    return { united }
  } catch (error) {
    return { united, why: `${at}: ${problem(error)}` }
  }
}

/**
 * The roads `engine`'s machine says it has now: its door on the tailnet,
 * from its own row of `network.shown`, and the relay it is reached at by
 * its host key, which a member's device reads too (#2835); `network.list`'s,
 * an admin's, from an engine from before `network.shown`. Each none where
 * it says none.
 */
export async function roadsHere(
  engine: Engine
): Promise<{ door?: string; relay?: string }> {
  try {
    const { machines, relay } = await engine.call("network.shown", {})
    return { door: machines.find((one) => one.here)?.doors[0], relay }
  } catch (error) {
    const unknown =
      error instanceof Refused &&
      (error.refusal.code === "invalid" || error.refusal.code === "not_found")
    if (!unknown) throw error
    const { doors, relay } = await engine.call("network.list", {})
    return { door: doors[0], relay }
  }
}

/** Keeps in the pairing of the machine `name`, just joined through its
 * relay, the door on the tailnet it says it has (`roadsHere`), where it
 * answers from here; its relay `keepsRelay` keeps. One it cannot keep is
 * told, and it is reached through its relay alone. */
export async function learnDoor(there: Engine, name: string): Promise<void> {
  try {
    const { door } = await roadsHere(there)
    if (door !== undefined) await device.hosts.learn(name, { door })
  } catch (error) {
    console.warn(`${name} is reached through its relay alone:`, error)
  }
}

/** Keeps the relay host `name` says it has, as its engine opens, and
 * forgets one it names no more (`""`): one joined at its door before
 * #3034 learns it so, with no new join. Main keeps it only for a machine
 * with no ssh. It goes with the engine's one record of a machine's roads
 * (#3045). */
export function keepsRelay(engine: Engine, name: string): void {
  roadsHere(engine)
    .then(async ({ relay = "" }) => {
      if (said.get(name) === relay) return
      await device.hosts.learn(name, { relay })
      said.set(name, relay)
    })
    .catch((error: unknown) => {
      console.warn(`${name} keeps the relay it had:`, error)
    })
}

/** The relay each host was last said to have, so an engine that opens
 * again with the same one asks main nothing. */
const said = new Map<string, string>()
