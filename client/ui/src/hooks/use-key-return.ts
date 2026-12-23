/**
 * The Window's Top layer says when a Pane must leave the keys alone
 * (#4563), and where a field or popup gives them back (#5043). Without
 * the stack, as in a Pane's own window, its tile is the fallback.
 */
import { createContext, useCallback, useContext } from "react"
import { focusedTile } from "../pane"

type KeysHeld = {
  held: (entry: string) => boolean
  subscribe: (listener: () => void) => () => void
  /** A popup opens (#5228); gives what it calls as it closes. */
  popup: () => () => void
  returnTo: (before: HTMLElement | null) => HTMLElement | null
}

export const KeysHeldContext = createContext<KeysHeld>({
  held: () => false,
  subscribe: () => () => {},
  popup: () => () => {},
  returnTo: (before) => before ?? focusedTile(),
})

/** Can this element still take the keys? The Pane it was in may now be
 * inert behind the list. */
export function keyTarget(at: Element | null): HTMLElement | null {
  return at instanceof HTMLElement &&
    at.isConnected &&
    at !== document.body &&
    !at.matches(":disabled") &&
    !at.closest("[hidden], [inert]")
    ? at
    : null
}

/** Ask at closing time. The element that opened a control may have gone. */
export function useKeyReturn() {
  const keys = useContext(KeysHeldContext)
  return useCallback(
    (before: Element | null) => keys.returnTo(keyTarget(before)),
    [keys]
  )
}
