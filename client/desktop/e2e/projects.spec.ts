/**
 * A change of a Project is a fact the window follows (ADR 0127; track 3,
 * WS9): one added, renamed or removed from outside the window, as `banda
 * project add` does from a terminal, shows in the open window at once. The
 * page is not loaded again, and its window never comes to the front: a
 * headless window takes no focus, and the test gives it none.
 */
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  firstThread,
  groupBy,
  leaveSidebar,
  pictures,
  sidebarOf,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** The card of the Thread named `title`: its name starts with it. */
const cardOf = (scope: Locator, title: string) =>
  scope.getByRole("option", { name: new RegExp(`^${title},`) })

test("a Project added, renamed and removed from a terminal shows in the open window at once, with no reload and no focus (ADR 0127, WS9)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await firstThread(page)
  const sidebar = sidebarOf(page)
  const panel = sidebar.getByRole("tabpanel")
  await groupBy(page, "Project")
  await sidebar.getByRole("button", { name: "View", exact: true }).blur()
  // The list holds still under the pointer (ADR 0098): away from it.
  await leaveSidebar(page)
  // The page as it is now: one loaded again would forget the mark, and
  // one that came to the front would count it.
  await page.evaluate(() => {
    const own = globalThis as unknown as { marked: boolean; fronts: number }
    own.marked = true
    own.fronts = 0
    addEventListener("focus", () => own.fronts++)
  })
  // A Project's header in the list grouped by Project, by its whole name.
  const header = (name: string) =>
    panel.getByRole("option", { name, exact: true })

  // Added from a terminal, with a Thread started there too: its header
  // and its Thread show.
  const folder = join(dir, "work", "lab")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok
    .id as string
  window.banda(
    "call",
    "agents.send",
    "--project",
    project,
    "--params",
    JSON.stringify({ harness: "fake", text: "Facts first", settings: null })
  )
  await expect(cardOf(panel, "Facts first")).toBeVisible()
  await expect(header("lab")).toBeVisible()

  // Renamed from a terminal: its header says so.
  window.banda(
    "call",
    "projects.update",
    "--params",
    JSON.stringify({ project, name: "Lab two" })
  )
  await expect(header("Lab two")).toBeVisible()
  await expect(header("lab")).toHaveCount(0)
  await expect(cardOf(panel, "Facts first")).toBeVisible()

  // Removed from a terminal: it goes, with its Thread.
  window.banda(
    "call",
    "projects.remove",
    "--params",
    JSON.stringify({ project })
  )
  await expect(header("Lab two")).toHaveCount(0)
  await expect(cardOf(panel, "Facts first")).toHaveCount(0)

  expect(
    await page.evaluate(() => {
      const own = globalThis as unknown as { marked: boolean; fronts: number }
      return [own.marked, own.fronts]
    })
  ).toEqual([true, 0])
})

/** A window on one Task of Work, with a Project "lab" beside it of two
 * Tasks, the first in front in the new window, with a message written in
 * it and not sent; and what its Message box and the Project are. */
async function labInFront() {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await firstThread(page)
  await composer.fill("Stay here")
  await composer.press("Enter")
  const folder = join(dir, "work", "lab")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok
    .id as string
  for (const text of ["Facts first", "Then words"])
    window.banda(
      "call",
      "agents.send",
      "--project",
      project,
      "--params",
      JSON.stringify({ harness: "fake", text, settings: null })
    )
  window.banda("act", "window.next")
  await cardOf(sidebarOf(page), "Facts first").click()
  const card = page.locator("[data-next-card]")
  await expect(card).toContainText("Facts first")
  const message = card.getByRole("textbox", { name: "Message to Fake AI" })
  await message.fill("and then the tests")
  return { page, folder, project, card, message }
}

/** The kinds of `project`'s Panes, and of every other's. */
async function panesOf(project: string) {
  const listed = (await window.asWindow("workspaces.list", {})) as {
    workspaces: { columns: { panes: { project: string; kind: string }[] }[] }[]
  }
  const all = listed.workspaces.flatMap((one) =>
    one.columns.flatMap((column) => column.panes)
  )
  const of = (its: boolean) =>
    all
      .filter((pane) => (pane.project === project) === its)
      .map((pane) => pane.kind)
      .sort()
  return { its: of(true), others: of(false) }
}

/** Removes `project` from a terminal, as another window or device does. */
const removeElsewhere = (project: string) =>
  window.banda(
    "call",
    "projects.remove",
    "--params",
    JSON.stringify({ project })
  )

test("a Project removed takes its Panes with it in the new window, whoever removed it, and no other Project's (#3970)", async () => {
  const { folder, project, card } = await labInFront()
  const panes = () => panesOf(project)
  await window.asWindow("workspaces.open", {
    project,
    kind: "files.tree",
    args: { dir: folder },
  })
  await expect
    .poll(panes)
    .toEqual({ its: ["agents.task", "files.tree"], others: ["agents.task"] })

  removeElsewhere(project)
  await expect.poll(panes).toEqual({ its: [], others: ["agents.task"] })
  await expect(card).not.toContainText("Facts first")
  await pictures(window, "project-removed")
})

test("a new Task with words not sent stays open as its Project is removed, for them to be taken out (#3970)", async () => {
  const { project, card, message } = await labInFront()
  await message.fill("")
  const { pane } = (await window.asWindow("workspaces.open", {
    project,
    kind: "agents.task",
    args: { thread: null },
  })) as { pane: string }
  window.banda("act", "pane.pick", "--args", JSON.stringify({ entry: pane }))
  const its = () => panesOf(project).then((panes) => panes.its)
  await expect.poll(its).toEqual(["agents.task", "agents.task"])
  const fresh = card
    .locator(`[data-tile="${pane}"]`)
    .getByRole("textbox", { name: "Message to Fake AI" })
  await fresh.fill("a plan for the lab")
  // Its Pane keeps where its words are, once they are written.
  await expect
    .poll(async () =>
      JSON.stringify(await window.asWindow("workspaces.list", {}))
    )
    .toContain('"draft":')
  removeElsewhere(project)
  await expect.poll(its).toEqual(["agents.task"])
  await expect(fresh).toHaveText("a plan for the lab")
  await pictures(window, "project-removed-draft")
})

test("before a Project is removed, the window says a message in one of its Tasks was not sent (#3970)", async () => {
  const { page, project, message } = await labInFront()
  window.banda("act", "projects.remove", "--args", JSON.stringify({ project }))
  const asks = page.getByRole("dialog", {
    name: 'Remove Project "lab" and delete its 2 Tasks, one with an unsent message?',
  })
  await expect(asks).toBeVisible()
  await pictures(window, "project-removed-asks")
  // Cancelled, all of it stays.
  await asks.getByRole("button", { name: "Cancel" }).click()
  await expect(asks).toBeHidden()
  await expect(message).toHaveText("and then the tests")
})
