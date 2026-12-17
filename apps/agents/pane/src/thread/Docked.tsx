/**
 * What the Apps dock on a Thread's composer (ADR 0132, #2030): the Slot
 * `thread.docked`, drawn above the Question's place, and the Questions a
 * filler says it draws itself, which get no drawer there.
 */
import type { Engine, ProjectId } from "@banda/contract"
import { useSlot } from "@banda/ui/slots"
import { useCallback, useState } from "react"
import { withClaim, withoutClaim } from "./claims"

/** How long a Question let go stays undrawn, in milliseconds. Its filler
 * mostly lets it go as it is answered, and hears so on another stream than
 * the Thread does: drawn at once, the Question would show here for a
 * moment, until the Thread heard the answer too (#3962). */
const LATE = 250

/** The Questions fillers draw themselves now, by their items' ids, and
 * how a filler says so (`DockedProps.claim`). One claimed twice stays so
 * until both let it go. */
export function useClaims(): {
  claimed: readonly string[]
  claim: (ask: string) => () => void
} {
  const [claimed, setClaimed] = useState<readonly string[]>([])
  const claim = useCallback((ask: string) => {
    setClaimed((was) => withClaim(was, ask))
    return () =>
      void setTimeout(() => setClaimed((was) => withoutClaim(was, ask)), LATE)
  }, [])
  return { claimed, claim }
}

/** What fills the Slot, in the modules' order. */
export function DockedSlot(props: {
  engine: Engine
  project: ProjectId
  thread: string
  claim: (ask: string) => () => void
}) {
  return useSlot("thread.docked").map(({ id, Fill }) => (
    <Fill key={id} {...props} />
  ))
}
