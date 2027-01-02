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

/** Whether `step` is the one done now, or one that waits. */
export const isNow = ({ state }: TaskStep) =>
  state === "in_progress" || state === "waits"

/** At most `most` steps of `plan` in a row, the one done now, or that waits,
 * or that is next, among them, and how many come before and after. */
export function around(plan: TaskStep[], most = plan.length) {
  const doing = plan.findIndex(isNow)
  const next = plan.findIndex(({ state }) => state === "pending")
  const now = doing >= 0 ? doing : next >= 0 ? next : plan.length
  const last = Math.max(0, plan.length - most)
  const from = Math.min(last, Math.max(0, now - Math.floor(most / 2)))
  const steps = plan.slice(from, from + most)
  const before = plan.slice(0, from)
  return {
    before: before.length,
    /** Those before are all done. */
    done: before.every(({ state }) => state === "done"),
    steps,
    after: plan.length - from - steps.length,
  }
}

/** The first step of `plan` that waits for the Person. */
export function waiting(plan: TaskStep[] | undefined): TaskStep | undefined {
  return plan?.find((step) => step.state === "waits")
}
