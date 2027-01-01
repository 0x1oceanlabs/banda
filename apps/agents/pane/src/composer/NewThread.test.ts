import type { ProjectId } from "@banda/contract"
import { expect, test } from "vitest"
import type { ThreadArgs } from "../thread/session"
import { movedArgs } from "./NewThread"

test("a new Thread moved to another machine drops its Harness and its folder's making; on its own machine it keeps them", () => {
  const draft: ThreadArgs = {
    thread: null,
    harness: "claude",
    title: "",
    scratch: "s1" as ProjectId,
    scratchCommand: "c1",
  }
  expect(movedArgs(draft, true)).toEqual({
    thread: null,
    harness: "claude",
    title: "",
    scratch: undefined,
    scratchCommand: "c1",
  })
  // A Harness of this machine may not be on arc: arc starts it on its own.
  expect(movedArgs(draft, false)).toEqual({
    thread: null,
    harness: "",
    title: "",
    scratch: undefined,
    scratchCommand: undefined,
  })
  // From arc back to this machine, the same; and none names a machine,
  // as the directory places its new Project.
  const there = { ...draft, host: "arc" }
  expect(movedArgs(there, false)).toMatchObject({
    harness: "",
    scratchCommand: undefined,
    host: undefined,
  })
  expect(movedArgs(there, true)).toMatchObject({
    harness: "claude",
    scratchCommand: "c1",
    host: undefined,
  })
  // The account its Person chose is one to find there, by its name.
  const team = { name: "team@", harness: "claude" }
  expect(movedArgs(draft, false, team).wanted).toEqual(team)
  expect(movedArgs(draft, true, team).wanted).toBeUndefined()
  // Not found there, it is looked for again on the next.
  const lacking = { ...draft, harness: "", wanted: team }
  expect(movedArgs(lacking, false).wanted).toEqual(team)
  // One its machine chose is chosen again, there as here.
  expect(movedArgs({ ...draft, harness: "" }, true).harness).toBe("")
  // The model and the mode chosen go along, and it knows that it went.
  const picks = { by: { claude: { plan: true } }, planned: true }
  expect(movedArgs({ ...draft, picks }, true).picks).toEqual({
    ...picks,
    went: true,
  })
})
