/**
 * A browser at a machine's door (ADR 0124, decision 6; SE5): the window,
 * once that machine has paired it; until then the card that asks to be.
 * A machine that says this device is its no more, in its own word, is
 * asked again: the page starts over with the pairing forgotten. A door
 * that proves another key than that machine's shows a card that says so,
 * and forgets it as the Person asks (`AnotherKey.tsx`). A page
 * older than that machine's Banda loads itself again (`stale.ts`).
 */
import { type Engine, mine } from "@banda/contract"
import { invitedIn } from "@banda/contract/door"
import { ownEngine } from "@banda/core"
import { toastsShow } from "@banda/ui/components/sonner"
import type { ReactNode } from "react"
import { device } from "../boot"
import { browser, machineAtDoor, machineLook, selfOf } from "../boot/browser"
import { followLook } from "../look"
import { servedAgain } from "../safe/starts"
import { followStale } from "./stale"
import { writingOn } from "./writing"

/**
 * Opens the window in the phone's app (#4354) on the machine the app
 * paired with: the app pairs, so the page shows no door's card of its
 * own, and follows that machine's look, as a browser's tab does.
 */
export function onPhone(open: (engine: Engine) => void): void {
  const engine = ownEngine(device.engine)
  followLook(machineLook(engine))
  open(engine)
}

/**
 * Opens the window with `open`, on the engine at the door, as the device
 * this machine paired; where it has paired none, `show`s the card that
 * asks, and opens once the Person allowed it. A card shown after `open`
 * stands in the window's place.
 */
export async function atDoor(
  open: (engine: Engine) => void,
  show: (card: ReactNode) => void
): Promise<void> {
  /** Starts over with the pairing forgotten: the page asks anew. */
  const again = () => browser.forget().then(servedAgain)
  const paired = () => {
    const engine = ownEngine(browser.engine)
    // Read while the machine that served the page answers: the one that
    // comes in its place may have no such file.
    const other = import("./AnotherKey")
    /** Whether the window was open, and may hold what is being written. */
    let used = false
    engine.watch((status) => {
      used ||= status.state === "open"
      if (status.state !== "refused") return
      // Another machine's door, or this one's made anew: what is forgotten
      // then is the Person's to say (#2057).
      if (status.another)
        return void other.then(async ({ AnotherKey, sayAnotherKey }) => {
          // A window in use says it at once, and does not wait for a name.
          if (used && toastsShow()) return sayAnotherKey()
          const machine = await machineAtDoor()
          // The window may have come as its name was asked.
          if (used && toastsShow()) return sayAnotherKey()
          show(<AnotherKey machine={machine} onPair={again} />)
        })
      // Why a door lets a device in no more, for good: it was removed
      // there, or the machine does not know it. A pipe on the way cannot
      // say so: only the host key's signature makes it the machine's.
      const { code } = status.refusal
      if (!status.signed || (code !== "revoked" && code !== "forbidden")) return
      void again()
    })
    // A browser has no look of its own: it shows this machine's, and
    // follows it (ADR 0146, decision 4).
    followLook(machineLook(engine))
    open(engine)
    // What its Panes say comes with the window's code, not with the card's.
    void import("../registry").then(({ saidNow }) =>
      followStale(engine, {
        mine: mine(),
        writing: writingOn(document, saidNow),
        door: machineAtDoor,
        load: servedAgain,
        kept: () => sessionStorage,
      })
    )
  }
  // The card's code is asked for with the pairing: a page that has
  // paired never draws it.
  const card = import("./Pairing")
  const asks = () => Promise.all([card, machineAtDoor()])
  // Reading an invitation takes it out of the address: not before all its
  // card needs is here, so a page loaded again until then has it still. One
  // of the machine this browser paired with draws no card, and waits for none.
  const invited = invitedIn(location.hash)
  const ready =
    invited && invited !== "cut" && !(await browser.knows(invited.hostKey))
      ? await asks()
      : undefined
  if (await browser.paired()) return paired()
  const [{ Pairing }, machine] = ready ?? (await asks())
  show(
    <Pairing
      machine={machine}
      suggested={selfOf(navigator.userAgent)}
      pair={browser.pair}
      onPaired={paired}
    />
  )
}
