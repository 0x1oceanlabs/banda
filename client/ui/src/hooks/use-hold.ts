import { useEffect } from "react"

/**
 * What a part holds that the page loaded again would lose and no field on
 * it shows: a file on its way up, a form half answered (#3928). Who would
 * load the page again by itself asks `isHeld` first; what a field holds it
 * sees for itself, but in one marked `data-saves`: what is typed there is
 * kept as it is typed, and who keeps it says when it is not.
 */
const holds = new Set<symbol>()

function hold(): () => void {
  const own = Symbol()
  holds.add(own)
  return () => void holds.delete(own)
}

/** Does `work`, and holds the page until it ends, however it ends. */
export async function holdFor<T>(work: () => Promise<T>): Promise<T> {
  const letGo = hold()
  try {
    return await work()
  } finally {
    letGo()
  }
}

/** Whether any part holds the page now. */
export const isHeld = (): boolean => holds.size > 0

/** Holds the page while `on`, and no longer than the part is drawn. */
export function useHold(on: boolean): void {
  useEffect(() => (on ? hold() : undefined), [on])
}
