import type { ProjectId } from "@banda/contract"
import type { FromTask } from "@banda/contract/agents"
import { expect, test, vi } from "vitest"
import { taskDoors } from "./doors"

test("a Task of another Project a chat names opens by the window's act there, or by its place's own way where no window runs one, as on a phone (#4904)", () => {
  const here = "here" as ProjectId
  const there = "there" as ProjectId
  const from = {
    project: there,
    thread: "t1",
    title: "Told",
    project_name: "There",
    machine: "arc",
  } as FromTask
  const pane = {
    kind: "agents.task",
    args: { thread: "t1", harness: "", title: "Told" },
  }
  const run = vi.fn()
  const open = vi.fn()
  taskDoors(here, run, open).openFrom(from)
  expect(run).toHaveBeenCalledWith("pane.follow", { project: there, pane })
  expect(open).not.toHaveBeenCalled()
  taskDoors(here, undefined, open).openFrom(from)
  expect(open).toHaveBeenCalledWith(pane, "right", there)
})
