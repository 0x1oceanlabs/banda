/**
 * Which window this device draws (ADR 0188, decision 2): the one it
 * knows, or the new one, built beside it until it does what the old one
 * does. It is a view, so the device's own (the window's principle 5): kept
 * in the page's storage beside the rest of the view, written to no file,
 * and one device's choice changes no other's. The action `window.next`
 * switches it, for a key, `banda act` and Settings alike; Here says which
 * is drawn (`next`), for what draws by it. A page reads the choice as it
 * starts: another page of the same device follows at its next start.
 */
import { useEffect, useState } from "react"
import type { Engine } from "@banda/contract"
import { Store } from "@banda/core"
import { useSelected } from "@banda/core/react"
import { keepNext, loadNext } from "../tiling/store"

/** One per Window: read from the device's storage as the Window starts,
 * and kept there at each switch. */
export class Which {
  readonly #next = new Store(loadNext())
  readonly get = this.#next.get
  readonly subscribe = this.#next.subscribe

  /** To the new window, or back to the one the device knows. */
  readonly switch = (): void => {
    const next = !this.#next.get()
    this.#next.set(next)
    keepNext(next)
  }
}

/** Whether the new window is drawn here, kept current, and the switch. */
export function useWhich(engine: Engine): {
  next: boolean
  switchWindow: () => void
} {
  const [which] = useState(() => new Which())
  const next = useSelected(which.subscribe, which.get)
  // Only while this device draws cards, a Pane an Agent opens beside
  // its Task belongs in the card (#4835). An older engine keeps placing
  // an explicit left or right in a separate column.
  useEffect(() => {
    if (next)
      return engine.stream(
        undefined,
        "workspaces.cards",
        {},
        () => {},
        () => {}
      )
  }, [engine, next])
  return { next, switchWindow: which.switch }
}
