import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  draftTask,
  FREE,
  nextCard,
  openTerminal,
  projectId,
  startWindow,
  textOf,
  type Window,
  sidebarOf,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

type Kept = {
  project?: string
  columns: { group?: string; panes: { id: string; kind: string }[] }[]
}

/**
 * Two Tasks with a loose terminal between them, in free Flow. Change to
 * row and use the arrangement actions, the same ones the CLI runs.
 */
async function freeThenRow(window: Window) {
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  window.banda("act", "workspace.new")
  await expect(nextCard(page).getByText("Nothing open")).toBeVisible()
  await openTerminal(page)
  const other = await draftTask(window)
  await other.composer.fill("again")
  await other.composer.press("Enter")
  await expect(other.thread.getByText("You said: again")).toBeVisible()
  window.banda("act", "flow.pick", "--args", JSON.stringify({ flow: "row" }))
  await expect
    .poll(() => textOf(join(window.dir, "config/tiling.toml")))
    .toContain('flow = "row"')
  const workspaces = () =>
    JSON.parse(window.banda("call", "workspaces.list")).ok.workspaces as Kept[]
  const standing = () =>
    workspaces()
      .filter((workspace) => workspace.columns.length > 0)
      .map((workspace) =>
        workspace.columns.map((c) => c.panes.map((pane) => pane.id))
      )
  return {
    arrange: () => window.banda("act", "workspaces.arrange"),
    unarrange: () => window.banda("act", "workspaces.unarrange"),
    workspaces,
    standing,
  }
}

test("Arrange by Project puts a Project's terminal first on its workspace, in no Group, and its Agents after it (ADR 0102, decision 9; ADR 0134, decision 3)", async () => {
  window = await startWindow({ files: FREE })
  const { arrange, workspaces } = await freeThenRow(window)

  // Arranged by the same action, on Work's workspace as the engine keeps
  // it: the terminal first, in no Group, and each Thread its Group.
  const work = projectId(window, "Work")
  const works = () =>
    workspaces().find((workspace) => workspace.project === work)
  const arranged = () => {
    const home = works()
    return {
      kinds: home?.columns.map((c) => c.panes.map((pane) => pane.kind)),
      loose: home !== undefined && home.columns[0]?.group === undefined,
      groups: new Set(home?.columns.map((c) => c.group ?? "none")).size,
    }
  }
  await arrange()
  await expect.poll(arranged).toEqual({
    kinds: [["terminal.terminal"], ["agents.task"], ["agents.task"]],
    loose: true,
    groups: 3,
  })

  // Again, nothing moves. The terminal's name comes when its shell runs,
  // which may be after all this: it is there first, so it is no move.
  const terminal = () => works()?.columns[0]?.panes[0]
  await expect.poll(terminal).toHaveProperty("named")
  const before = works()
  await arrange()
  expect(works()).toEqual(before)
})

test("Arrange by Project's toast undoes it and restores focus (ADR 0102, decision 9)", async () => {
  window = await startWindow({ files: FREE })
  const { page } = window
  const { arrange, standing } = await freeThenRow(window)
  const toasts = page
    .getByRole("region", { name: "Notifications" })
    .getByRole("listitem")
  const arranged = toasts.filter({ hasText: "Arranged by Project" })
  const before = standing()
  // The Pane in front, which the view brings back along with it.
  const again = page
    .locator("[data-next-card]")
    .getByRole("region", { name: "again", exact: true })

  // Undo, on the toast: every Pane back where it stood.
  await arrange()
  await expect.poll(standing).not.toEqual(before)
  await arranged.getByRole("button", { name: "Undo" }).click()
  await expect.poll(standing).toEqual(before)
  await expect(arranged).toBeHidden()
  await expect(again).toHaveAttribute("data-focused", "true")

  // The card keeps Undo's shortcut only while the toast offers it.
  // The message box gets its own Undo first (#5050).
  await arrange()
  await expect.poll(standing).not.toEqual(before)
  await arranged.hover()
  const chat = again.getByRole("textbox", { name: "Message to Fake AI" })
  await chat.press("a")
  await expect(chat).toHaveText("a")
  await chat.press("ControlOrMeta+z")
  await expect(chat).toHaveText("")
  await expect(arranged).toBeVisible()
  expect(standing()).not.toEqual(before)
  await sidebarOf(page).getByRole("listbox").press("ControlOrMeta+z")
  await expect.poll(standing).toEqual(before)
  await expect(arranged).toBeHidden()

  // Arranged already: it says so, with nothing to undo.
  await arrange()
  await arrange()
  await expect(toasts.filter({ hasText: "Already arranged" })).toBeVisible()
})

test("Arrange by Project's Undo is refused once a Pane closed since, in the engine's words, and nothing moves (ADR 0102, decision 9)", async () => {
  window = await startWindow({ files: FREE })
  const { page } = window
  const { arrange, unarrange, standing, workspaces } = await freeThenRow(window)
  const before = standing()
  await arrange()
  await expect.poll(standing).not.toEqual(before)
  const arranged = standing()
  // A Task's Agent stays on Alt+W. Close the loose terminal instead.
  const terminal = workspaces()
    .flatMap((one) => one.columns.flatMap((column) => column.panes))
    .find((pane) => pane.kind === "terminal.terminal")!
  await window.asWindow("workspaces.close", { pane: terminal.id })
  await expect.poll(() => standing().flat(2).length).toBe(2)
  const closed = standing()
  expect(closed).not.toEqual(arranged)

  // The same action as the toast's Undo.
  await unarrange()
  await expect(
    page
      .getByRole("region", { name: "Notifications" })
      .getByRole("listitem")
      .filter({ hasText: "Can't undo: the workspaces changed." })
  ).toBeVisible()
  expect(standing()).toEqual(closed)
})
