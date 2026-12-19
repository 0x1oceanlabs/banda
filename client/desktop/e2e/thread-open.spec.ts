import { expect, test } from "@playwright/test"
import {
  firstThread,
  projectId,
  startWindow,
  tasksOf,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Task's Pane opened by its ID alone, as an Agent's open_pane and workspaces.open give it, draws the Task (#3284)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  const { thread, composer } = await firstThread(page)
  await composer.fill("hello there")
  await composer.press("Enter")
  await expect(thread.getByText("hello there").first()).toBeVisible()
  const task = tasksOf(window)[0]!.id

  // Its Pane closed, so the next opens anew, by `{thread}` alone.
  const listed = (await window.asWindow("workspaces.list")) as {
    workspaces: { columns: { panes: { id: string; kind: string }[] }[] }[]
  }
  const panes = listed.workspaces.flatMap((one) =>
    one.columns.flatMap((column) => column.panes)
  )
  const pane = panes.find((one) => one.kind === "agents.task")!.id
  await window.asWindow("workspaces.close", { pane })
  await expect(thread).toHaveCount(0)

  const project = projectId(window, "Work")
  await window.asWindow("workspaces.open", {
    project,
    kind: "agents.task",
    args: { thread: task },
  })
  await expect(thread.getByText("hello there").first()).toBeVisible()
  await expect(
    page.getByText("This Pane could not show what it keeps.")
  ).toHaveCount(0)
})
