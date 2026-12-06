/**
 * How far a Task's Plan is (ADR 0163): what its count says, in the
 * details card, on the card's button and in the sidebar's row.
 */
import type { TaskStep } from "@banda/contract/agents"

export type Progress = {
  done: number
  of: number
  /** A step waits for the Person: the count takes the attention's colour. */
  waits: boolean
}

/** How far `plan` is; none for no Plan. */
export function progress(plan: TaskStep[] | undefined): Progress | null {
  if (!plan || plan.length === 0) return null
  return {
    done: plan.filter((step) => step.state === "done").length,
    of: plan.length,
    waits: plan.some((step) => step.state === "waits"),
  }
}
