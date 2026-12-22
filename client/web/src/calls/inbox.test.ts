import type { ProjectId } from "@banda/contract"
import type { Inbox } from "@banda/contract/calls"
import type { Inboxed } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { taken, viewKey } from "./inbox"

const project = "p" as ProjectId
const lists: Inboxed = {
  take: (_, piece) => (piece.type === "listed" ? piece.list : undefined),
  Watch: () => null,
}

// A window of the last Dev takes the agents' lists alone (b1): what a
// newer engine says beside them it lets go, and reads each list as before.
test("a window that takes fewer lists than its inbox says lets the others go and reads its own as before", () => {
  const agentsOnly = new Map([["agents", lists]])
  const first: Inbox = {
    type: "listed",
    project,
    module: "agents",
    list: { at: 1, tasks: [] },
    takes: ["agents", "terminal"],
  }
  const views = taken({}, first, agentsOnly)
  expect(views[viewKey("agents", project)]?.view).toEqual({ at: 1, tasks: [] })
  const terminal: Inbox = {
    type: "listed",
    project,
    module: "terminal",
    list: { terminals: [] },
  }
  expect(taken(views, terminal, agentsOnly)).toBe(views)
  const whole: Inbox = { type: "whole", projects: [project], takes: ["agents"] }
  expect(taken(views, whole, agentsOnly)).toBe(views)
})
