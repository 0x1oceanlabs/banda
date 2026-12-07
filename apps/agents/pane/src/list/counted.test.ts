import type { Calls, ListedThread, Stand, Stands } from "@banda/contract/agents"
import { isAway, standOf, takes } from "@banda/ui/status"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "vitest"
import { listedOf } from "./rows"

/** `apps/agents/counted.json`: where each Thread stands at `now` as the
 * bar counts it, null when the bar leaves it out. The engine's copy of the rule,
 * `counted()` in counts.rs for `banda status`, reads the same cases. */
const { now, cases } = JSON.parse(
  readFileSync(join(import.meta.dirname, "../../../counted.json"), "utf8")
) as {
  now: number
  cases: { case: string; thread: ListedThread; counted: Stands | null }[]
}

/** A count the bar may show (`Count` in the sidebar's settings). */
type Count = Parameters<typeof takes>[0]

/** Every count the bar may show, in one order. */
const COUNTS = Object.keys({
  asking: true,
  done: true,
  waiting: true,
  working: true,
} satisfies Record<Count, true>) as Count[]

/** The counts `banda status` adds a Thread to by why it calls its
 * Person, else where it stands (`AgentCounts::of` in counts.rs): what
 * fails is in `asking`, and all of its Person's turn in `waiting`; one
 * that woke from Later, or that a step of its Plan holds, only there. In
 * `COUNTS`' order. */
const ADDS: Record<Calls | Exclude<Stand, "turn">, Count[]> = {
  working: ["working"],
  asking: ["asking", "waiting"],
  failed: ["asking", "waiting"],
  done: ["done", "waiting"],
  woke: ["waiting"],
  held: ["waiting"],
  waits_on: [],
  // The bar leaves these out: no case counts them.
  open: [],
  later: [],
  archived: [],
}

/** The counts that take a Thread that stands so: its Person's turn by
 * why it calls them. */
function adds({ stand, calls }: Stands): Count[] {
  if (stand !== "turn") return ADDS[stand]
  expect(calls, "a Task in its Person's turn says why").toBeDefined()
  return calls ? ADDS[calls] : []
}

test("the shared cases are there", () => {
  expect(cases.length).toBeGreaterThanOrEqual(10)
})

// The Thread as the sidebar lists it (`listedOf`: `markOf` and the
// archive), where it stands and which counts take it (`status.ts`), as the
// bar's tally reads them: what is put away no count takes.
test.each(cases)(
  "the bar counts a Task as banda status does: $case",
  ({ case: name, thread, counted }) => {
    // `agents.toml` holds a Task whose Plan waits, as by default.
    const listed = listedOf(thread, thread.harness, undefined, true)
    const stand = standOf(listed, now)
    const bar = isAway(stand)
      ? []
      : COUNTS.filter((count) => takes(count, stand, listed.mark))
    expect(
      bar,
      `"${name}": the window's bar and \`banda status\` (counts.rs) count it in different counts`
    ).toEqual(counted ? adds(counted) : [])
    // Waits on adds to no count: where it stands says it apart.
    expect(
      stand === "waits_on",
      `"${name}": the window and \`banda status\` differ on Waits on`
    ).toBe(counted?.stand === "waits_on")
  }
)
