import { useEffect, useState } from "react"
import { type Does, type Held, heldDoing, HOLD, sameDoes } from "../status"

/**
 * What an Agent at work `does`, as words say it (ADR 0099, decision 2):
 * held as a Mark holds what it shows, each doing at least `HOLD`
 * (`heldDoing`), so a card's or a head's words do not flicker and never
 * disagree with the Mark beside them. A first shows at once; a next one,
 * once the one shown has held. Nothing holds, and nothing waits, while it
 * does nothing.
 */
export function useHeldDoes(does: Does | undefined): Does | undefined {
  const [held, setHeld] = useState<Held<Does> | undefined>(
    () => does && { doing: does, since: Date.now() }
  )
  if (!does && held) setHeld(undefined)
  const waits = does && !(held && sameDoes(held.doing, does))
  useEffect(() => {
    if (!waits || !does) return
    const timer = setTimeout(
      () => setHeld((was) => heldDoing(was, does, Date.now(), sameDoes)),
      held ? held.since + HOLD - Date.now() : 0
    )
    return () => clearTimeout(timer)
  }, [waits, does, held])
  return waits && held ? held.doing : does
}
