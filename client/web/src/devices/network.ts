/**
 * The Person's network as a window carries it between the machines it
 * reaches (ADR 0164, decisions 3 to 5): each machine keeps the network's
 * signed log, and until the machines reach each other's doors themselves,
 * a window that reaches two hands one what the other has. A machine from
 * before the network takes none of it, and is paired by key as before.
 */
import type { Engine } from "@banda/contract"
import type { Listed } from "@banda/contract/devices"
import { problem } from "@banda/ui/lib/words"
import type { Reached } from "./asking"

/** The most characters a machine's name holds in the network's log. */
const NAME_MOST = 64

/**
 * Hands each machine of `into` the network's log as `from` has it, and
 * `from` what each answers, so a device let in or removed on one is so
 * on the others of its network at once. One that does not answer, is of
 * another network or is from before it takes nothing. Says which of
 * `into` took it, in their order.
 */
export async function share(
  from: Engine,
  into: readonly Engine[]
): Promise<boolean[]> {
  let took = into.map(() => false)
  if (into.length === 0) return took
  try {
    const entries = await from.call("devices.log", {})
    // Another machine's word: only a log is handed on.
    if (!Array.isArray(entries)) return took
    const back = await Promise.allSettled(
      into.map((engine) => engine.command("devices.take", { entries }))
    )
    took = back.map((one) => one.status === "fulfilled")
    // Each answers its whole log: only what `from` lacks goes back.
    const had = new Set(entries.map((one) => JSON.stringify(one)))
    const news = back.flatMap((one) =>
      one.status === "fulfilled" && Array.isArray(one.value)
        ? one.value.filter((entry) => !had.has(JSON.stringify(entry)))
        : []
    )
    if (news.length > 0)
      await from.command("devices.take", { entries: [...entries, ...news] })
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
 * (`reach`, by its host key) is handed the removal, the removed one too,
 * which lets go of the network and of its devices so. Says, by their
 * names, the machines still in the network that did not take it: those
 * trust it until they do.
 */
export async function expel(
  home: Engine,
  gone: string,
  reach: (hostKey: string) => Reached | undefined
): Promise<{ missed: string[] }> {
  const { machines } = await home.call("devices.list", {})
  await home.command("devices.remove_machine", { host_key: gone })
  const reached = machines.flatMap(({ here, host_key }) => {
    const at = here ? undefined : reach(host_key)
    return at ? [{ ...at, host_key }] : []
  })
  const took = await share(
    home,
    reached.map(({ engine }) => engine)
  )
  const heard = new Set(
    reached.filter((_, i) => took[i]).map(({ host_key }) => host_key)
  )
  return {
    missed: machines
      .filter((one) => !one.here && one.host_key !== gone)
      .filter((one) => !heard.has(one.host_key))
      .map(
        (one) =>
          reach(one.host_key)?.name ?? one.name ?? "A machine of your network"
      ),
  }
}

/** Whether the machine of the host key `hostKey` signs for the network
 * `listed`'s machine is in, as another machine than that one. */
export const signsBeside = (listed: Listed, hostKey: string): boolean =>
  (listed.machines as Listed["machines"] | undefined)?.some(
    (one) => one.host_key === hostKey && !one.here
  ) ?? false

/** The host keys of the machines that sign for the network `listed`'s
 * machine is in; none for a machine from before the network. */
const members = (listed: Listed): string[] | undefined =>
  (listed.machines as Listed["machines"] | undefined)?.map(
    (one) => one.host_key
  )

/**
 * Makes the machine `x` and the machine `home` one network, where they
 * are two: the one that is alone in its network joins the other's, `x`
 * where both are (`devices.admit` there, `devices.join` here), and each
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
    const entries = await into.engine.command("devices.admit", {
      host_key: joins.listed.host_key,
      name: [...joins.name].slice(0, NAME_MOST).join(""),
    })
    at = joins.name
    const joined = await joins.engine.command("devices.join", { entries })
    united = true
    at = into.name
    await into.engine.command("devices.take", { entries: joined.entries })
    return { united }
  } catch (error) {
    return { united, why: `${at}: ${problem(error)}` }
  }
}
