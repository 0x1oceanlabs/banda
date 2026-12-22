/** Which name and icon Add shows and which it writes on the machine
 * once it answers (ADR 0095, decision 3). */
import type { Engine } from "@banda/contract"
import type { Named } from "@banda/contract/machines"
import type { HostTest, KeptHosts, Shown } from "@banda/core"
import { everNamed } from "@banda/ui/hooks/use-status"
import { writeMachine } from "./machine-settings"
import { type Beside, type Settled, settle, unwritten } from "./machines"

/** The machines shown: this one (`here`) first, then those of `hosts`
 * but machine `except`. */
export const shownBeside = (
  here: Named | undefined,
  hosts: readonly Shown[],
  except?: string
): Beside[] => [
  ...(here ? [here] : []),
  ...hosts
    .filter((one) => one.name !== except)
    .map(({ name, named }) => (everNamed(name) ? named : { name: named.name })),
]

/** Connect previews what would be written now. At an address already
 * shown, main would refuse Add, so show the machine as it is. */
export function preview(
  { address, test }: { address: string; test: HostTest },
  here: Named | undefined,
  hosts: readonly Shown[]
) {
  const already = hosts.find((one) => one.state.ssh === address)
  const settled =
    test.state === "found" && test.named
      ? settle(test.named, address, already ? [] : shownBeside(here, hosts))
      : undefined
  return { already, settled }
}

/**
 * Wait for the first welcome, then write only what clashes with the
 * other machines shown then (ADR 0095, decision 3). Return what was
 * written or why it failed. An older engine may give no name or icon.
 * A machine listed before (`renewed`) keeps its own: nothing is written.
 */
export async function settleAdded(
  engine: Engine,
  key: string,
  kept: KeptHosts,
  renewed = false
): Promise<{ settled: Settled; failed?: string } | undefined> {
  const said = await new Promise<unknown>((done) => {
    let heard = false
    let stop: (() => void) | undefined = undefined
    stop = engine.watch((status) => {
      if (heard || status.state !== "open") return
      heard = true
      done(status.named)
      stop?.()
    })
    // `watch` tells the status at once: an engine open already.
    if (heard) stop()
  })
  if (!said) return undefined
  // This machine and the others can change even after Settings closes.
  const others = renewed
    ? []
    : shownBeside(kept.hereNamed.get(), kept.get(), key)
  const settled = settle(said, key, others)
  let pending = settled
  try {
    if (settled.sameName !== undefined) {
      await writeMachine(engine, "name", settled.named.name)
      // This name stands even if writing the icon fails.
      pending = { named: settled.named, sameIcon: settled.sameIcon }
    }
    if (settled.sameIcon !== undefined)
      await writeMachine(engine, "icon", settled.named.icon)
    return { settled }
  } catch (error) {
    return unwritten(pending, error)
  }
}
