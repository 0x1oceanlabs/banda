import { useSyncExternalStore } from "react"

/** What the Window marks its root with while it has the phone's form
 * (ADR 0124, SE6), as the styles read it (`[data-phone]`). */
const PHONE = "data-phone"

/** Whether the Window has the phone's form now. */
export const phoneForm = (): boolean =>
  document.documentElement.hasAttribute(PHONE)

const follow = (changed: () => void) => {
  const observer = new MutationObserver(changed)
  observer.observe(document.documentElement, { attributeFilter: [PHONE] })
  return () => observer.disconnect()
}

/** Whether the Window has the phone's form, as it changes: one Pane the
 * whole screen, with no tiling and no keys. A Pane asks it for what it
 * leaves out there; the Window says which form it has. */
export const usePhone = (): boolean =>
  useSyncExternalStore(follow, phoneForm, () => false)
