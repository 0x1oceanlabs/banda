/**
 * A Project's pull requests as the window's items (ADR 0076): pure, so
 * plain tests cover it.
 */
import type { Listed as Pulls, Pull } from "@banda/contract/pulls"
import { pullStateOf } from "@banda/ui/lib/pulls"
import type { Listed } from "@banda/ui/pane"

/** What an item on a Thread takes of it: its id, its Agent, what a click
 * opens. */
export type Thread = Pick<Listed, "id" | "pane"> & { agent: string }

/** The Threads among a Project's items, as `itemsOf` takes them: each one
 * an Agent works in. */
export function threadsIn(listed: readonly Listed[]): Thread[] {
  return listed.flatMap(({ id, agent, pane }) =>
    agent === undefined ? [] : [{ id, agent, pane }]
  )
}

/**
 * One item for each of `threads` that links a pull request, `on` its
 * Agent (ADR 0029, decision 6), with its pull requests in the order the
 * engine lists them, the most urgent first: the sidebar puts them on the
 * Thread's card (ADR 0098, decision 8), and the item has no row of its
 * own. Its mark rests, so it calls no one. A Thread the window does not
 * list has none.
 */
export function itemsOf(pulls: Pulls, threads: readonly Thread[]): Listed[] {
  const linked = new Map<string, Pull[]>()
  for (const pull of pulls.pulls)
    for (const thread of pull.tasks)
      linked.set(thread, [...(linked.get(thread) ?? []), pull])
  return threads.flatMap(({ id, agent, pane }) => {
    const its = linked.get(id)
    if (!its) return []
    return [
      {
        id: `pulls:${id}`,
        title: its.map(({ number }) => `#${number}`).join(", "),
        mark: "rest",
        // When it last changed on GitHub; 0 before it was read.
        changed: Math.max(
          0,
          ...its.map((pull) => pull.snapshot?.updated_at ?? 0)
        ),
        on: agent,
        pane,
        pulls: its,
      },
    ]
  })
}

/** Only a handoff or a blocker takes space beside the title. The engine
 * decides what is needed and whose turn it is (ADR 0076). */
export function nextStep({ need, turn }: Pull): string | undefined {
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
export function noVerdict({ snapshot }: Pull): string {
  if (!snapshot) return ""
  if (snapshot.counted.total) return "Checks skipped"
  return snapshot.checks_due ? "Awaiting checks" : "No checks"
}

/** Folded, the head keeps the single number or the number of failing
 * pull requests. While open, the rows themselves show these. */
export function sumOf(pulls: readonly Pull[], folded: boolean): string {
  const [first] = pulls
  if (first && pulls.length === 1) {
    const { snapshot, number } = first
    if (!snapshot) return folded ? `#${number}` : ""
    const state = pullStateOf(first)
    const status =
      state === "failed" || state === "running"
        ? `${snapshot.counted[state]} ${state}`
        : (state ?? noVerdict(first))
    return folded ? `#${number} · ${status}` : status
  }
  const open = pulls.filter(
    ({ snapshot }) => !snapshot || snapshot.state === "open"
  )
  if (open.length) {
    const failed =
      folded && open.filter((pull) => pullStateOf(pull) === "failed").length
    return `${open.length} open` + (failed ? ` · ${failed} failed` : "")
  }
  return (["merged", "closed"] as const)
    .map((state) => ({
      state,
      many: pulls.filter((pull) => pull.snapshot?.state === state).length,
    }))
    .filter(({ many }) => many > 0)
    .map(({ state, many }) => `${many} ${state}`)
    .join(", ")
}
