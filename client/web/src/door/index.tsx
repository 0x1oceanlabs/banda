/**
 * A browser at a machine's door (ADR 0124, decision 6; SE5): the window,
 * once that machine has paired it; until then the card that asks to be.
 * A machine that says this device is its no more, in its own word, is
 * asked again: the page starts over with the pairing forgotten.
 */
import type { Engine } from "@banda/contract"
import type { Machine } from "@banda/contract/devices"
import { ownEngine } from "@banda/core"
import type { ReactNode } from "react"
import {
  browser,
  machineAtDoor,
  machineLook,
  selfOf,
  takeInvitation,
} from "../boot/browser"
import { followLook } from "../look"
import { servedAgain } from "../safe/starts"

/**
 * Opens the window with `open`, on the engine at the door, as the device
 * this machine paired; where it has paired none, `show`s the card that
 * asks, and opens once the Person allowed it.
 */
export async function atDoor(
  open: (engine: Engine) => void,
  show: (card: ReactNode) => void
): Promise<void> {
  const paired = () => {
    const engine = ownEngine(browser.engine)
    engine.watch((status) => {
      if (status.state !== "refused" || !status.signed) return
      // Why a door lets a device in no more, for good: it was removed
      // there, or the machine does not know it. A pipe on the way cannot
      // say so: only the host key's signature makes it the machine's.
      const { code } = status.refusal
      if (code !== "revoked" && code !== "forbidden") return
      // Served again, the page asks by the invitation it was opened by.
      void browser.forget().then(() => {
        taken.back()
        servedAgain()
      })
    })
    // The other machines this device was handed, now and as the window
    // that allowed it hands them: kept for the next start. One with a
    // door the page was not served for is reached once it is served again.
    // An engine from before it says them ends the stream: none, then.
    const handed = (machines: readonly Machine[]) =>
      void browser.hosts.hand(machines).then((again) => again && servedAgain())
    engine.stream(undefined, "devices.machines", {}, handed, () => {})
    // A browser has no look of its own: it shows this machine's, and
    // follows it (ADR 0146, decision 4).
    followLook(machineLook(engine))
    open(engine)
  }
  // The card's code is asked for with the pairing: a page that has
  // paired never draws it.
  const card = import("./Pairing")
  // Taken out of the address either way: one paired already needs none,
  // unless its machine lets it in no more.
  const taken = takeInvitation()
  const { invited } = taken
  const kept = await browser.paired()
  // A pairing with another machine than the invitation names is of a
  // door that is here no more: the invitation is what counts.
  const stale =
    kept && typeof invited === "object" && kept.hostKey !== invited.hostKey
  if (stale) await browser.forget()
  else if (kept) return paired()
  const [{ Pairing }, machine] = await Promise.all([card, machineAtDoor()])
  show(
    <Pairing
      machine={machine}
      suggested={selfOf(navigator.userAgent)}
      pair={browser.pair}
      invited={invited}
      onPaired={paired}
    />
  )
}
