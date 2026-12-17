import type { ProjectId } from "@banda/contract"
import { expect, test } from "vitest"
import { RemovedProjects } from "./removed"
import { project } from "./testing"

test("a Project is removed once its machine's engine said it and says it no more, and no machine says it; who waits hears each one go (#3970)", () => {
  const removed = new RemovedProjects()
  const says = (machine: string, ...ids: string[]) =>
    removed.said(
      machine as ProjectId,
      ids.map((id) => project(id))
    )
  const gone = (...ids: string[]) =>
    ids.filter((id) => removed.get()(id as ProjectId))
  let heard = 0
  const stop = removed.subscribe(() => void (heard += 1))
  says("m0", "mine", "other")
  says("m1", "r1", "r2", "r3")
  expect(gone("mine", "r1", "never")).toEqual([])

  // Each as its own machine's engine says it no more.
  says("m0", "other")
  expect(gone("mine", "other", "r1")).toEqual(["mine"])
  says("m1", "r2", "r3")
  expect(gone("mine", "r1", "r2")).toEqual(["mine", "r1"])
  expect(heard).toBe(2)
  // Said again as it was, or with one more, nothing went.
  says("m1", "r2", "r3")
  says("m1", "r2", "r3", "r4")
  expect(heard).toBe(2)

  // One a machine says, its own again or another, is there; gone once
  // more, it is heard once more.
  says("m0", "other", "r1")
  says("m1", "r2", "r3", "r4", "mine")
  expect(gone("mine", "r1")).toEqual([])
  expect(heard).toBe(2)
  says("m1", "r2", "r3", "r4")
  expect(gone("mine", "r1")).toEqual(["mine"])
  expect(heard).toBe(3)
  // Another machine's first list takes none of these out.
  says("m2", "q1")
  expect(heard).toBe(3)
  stop()
})
