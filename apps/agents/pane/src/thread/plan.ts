/**
 * How far a Task's Plan is (ADR 0163): what its count says, in the
 * details card, on the card's button and in the sidebar's row.
 */
import type { TaskStep } from "@banda/contract/agents"
import type { PlanProgress } from "@banda/ui/pane"

/** How far `plan` is; none for no Plan. */
export function progress(plan: TaskStep[] | undefined): PlanProgress | null {
  if (!plan || plan.length === 0) return null
  const doing = plan.find((step) => step.state === "in_progress")?.text
  return {
    done: plan.filter((step) => step.state === "done").length,
    of: plan.length,
    waits: waiting(plan) !== undefined,
    ...(doing && { doing }),
  }
}

/** The first step of `plan` that waits for the Person. */
export function waiting(plan: TaskStep[] | undefined): TaskStep | undefined {
  return plan?.find((step) => step.state === "waits")
}
