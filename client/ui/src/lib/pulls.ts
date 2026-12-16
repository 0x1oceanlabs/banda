/**
 * How a pull request stands, as a few words and a colour say it: on its
 * Task's card in the sidebar (ADR 0098, decision 8) and in the Task's
 * details (#3827). One place, so the two never say one two ways. Pure, so
 * plain tests cover it.
 */
import type { Checks, Pull } from "@banda/contract/pulls"

/** Its checks passed, failed or run; merged; closed. */
export type PullState = "passed" | "failed" | "running" | "merged" | "closed"

/** Each sum of a pull request's checks, as its state. */
const CHECKS: Readonly<Record<Checks, PullState>> = {
  passing: "passed",
  failing: "failed",
  running: "running",
}

/** How `pull` stands, by GitHub's last read: merged or closed, else its
 * checks summed up (ADR 0076, decision 2). None before it was read, or
 * with no checks. */
export function pullStateOf({ snapshot }: Pull): PullState | undefined {
  if (snapshot?.state === "merged" || snapshot?.state === "closed")
    return snapshot.state
  return snapshot?.checks && CHECKS[snapshot.checks]
}

/** What a screen reader hears of each state: "checks passed". */
export const PULL_SAID: Readonly<Record<PullState, string>> = {
  passed: "checks passed",
  failed: "checks failed",
  running: "checks running",
  merged: "merged",
  closed: "closed",
}

/** The colour of each state's mark, as its need's on the bar (ADR 0076,
 * decision 3); one that landed keeps the text's. */
export const PULL_COLOUR: Readonly<Partial<Record<PullState, string>>> = {
  passed: "text-added",
  failed: "text-destructive",
  running: "text-mark-working",
}
