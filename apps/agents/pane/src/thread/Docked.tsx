/**
 * What the Apps dock on a Thread's composer (ADR 0132, #2030): the Slot
 * `thread.docked`, drawn above the Question's place, and the Questions a
 * filler says it draws itself, which get no drawer there.
 */
import type { Engine, ProjectId } from "@banda/contract"
import { useSlot } from "@banda/ui/slots"
import { startTransition, useCallback, useState } from "react"
import { withClaim, withoutClaim } from "./claims"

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
    // What the Thread heard is drawn before: an answered Question's card
    // goes as its answer comes, and is not to show here in between.
    return () =>
      startTransition(() => setClaimed((was) => withoutClaim(was, ask)))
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
