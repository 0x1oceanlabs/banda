/** The words in Task details. The engine orders the pull requests and
 * decides whose turn it is. The sidebar shares the same states. */
import type { Pull } from "@banda/contract/pulls"
import { PULL_SAID, pullStateOf } from "@banda/ui/lib/pulls"

/** Only a handoff or a blocker takes space beside the title. The engine
 * decides what is needed and whose turn it is (ADR 0076). */
function nextStep({ need, turn }: Pull): string | undefined {
  switch (need) {
    case "failing":
      if (turn === "agent") return "Agent’s turn"
      if (turn === "person") return "Your turn"
      return
    case "review":
      return turn === "person" ? "Your review" : "Review"
    case "conflicts":
      return "Conflict"
    case "changes":
      return "Needs edits"
  }
}

/** No verdict yet. GitHub may have reported only skipped checks. */
function noVerdict({ snapshot }: Pull): string {
  if (!snapshot) return ""
  if (snapshot.counted.total) return "Checks skipped"
  return snapshot.checks_due ? "Awaiting checks" : "No checks"
}

/** The words and mark of one row, including its full accessible name. */
export function rowOf(pull: Pull) {
  const title = pull.snapshot?.title
  const state = pullStateOf(pull)
  const step = nextStep(pull)
  const number = `#${pull.number}`
  const words = [
    title,
    number,
    state ? PULL_SAID[state] : noVerdict(pull),
    step,
    "Open beside the Task",
  ]
    .filter(Boolean)
    .join(" · ")
  return { title, number, state, step, words }
}

/** Folded, keep the number of the single PR, or how many have failures.
 * Also name the most urgent open PR to a screen reader (ADR 0076). */
export function headOf(pulls: readonly Pull[], folded: boolean) {
  const [first] = pulls
  if (first && pulls.length === 1) {
    const { snapshot, number } = first
    const state = pullStateOf(first)
    const status =
      snapshot && (state === "failed" || state === "running")
        ? `${snapshot.counted[state]} ${state}`
        : (state ?? noVerdict(first))
    const sum = folded
      ? [`#${number}`, status].filter(Boolean).join(" · ")
      : status
    return { name: "Pull request", sum }
  }
  let open = 0,
    failed = 0,
    merged = 0,
    closed = 0
  for (const pull of pulls) {
    const state = pullStateOf(pull)
    if (state === "merged") merged++
    else if (state === "closed") closed++
    else {
      open++
      if (state === "failed") failed++
    }
  }
  const sum = open
    ? `${open} open` + (folded && failed ? ` · ${failed} failed` : "")
    : [merged && `${merged} merged`, closed && `${closed} closed`]
        .filter(Boolean)
        .join(", ")
  const urgent =
    folded && first?.snapshot?.state === "open" && pullStateOf(first)
  const spoken = urgent ? `, #${first.number} ${PULL_SAID[urgent]}` : undefined
  return { name: "Pull requests", sum, spoken }
}
