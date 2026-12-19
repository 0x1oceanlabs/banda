/**
 * A Person makes an Arc in the new window (#3842; #2742, rows 73 and 74):
 * a new one by "New Arc", the last line of the Arcs' folder, or of a Task
 * by "Make this Arc…" in its menu, and turns one back; a line's own menu
 * (#3924). Its pictures are `next-arc-new-*.png`, `next-arc-ask-*.png`,
 * `next-arc-choose-*.png`, `next-arc-menu-*.png` and
 * `next-arc-name-*.png`, wide and narrow, in the dark and the light. A
 * first run is the first Arc's (#3892): `next-arc-first-*.png` and
 * `next-arc-first-sent-*.png`; with Tasks and no Arc, its line
 * `next-arc-nomain-*.png` and its draft `next-arc-nomain-open-*.png`.
 */
import { expect, test } from "@playwright/test"
import {
  call,
  firstThread,
  leaveSidebar,
  pictures,
  send,
  projectId,
  sidebarOf,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

test("New Arc's page names the Arc by the Project it hears, its line says draft till its first message starts it; a Task becomes an Arc from its menu and goes back; a line has its own menu (#3842, #3924)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  await firstThread(page)
  await send(window, "chief")
  await send(window, "read one")
  window.banda("act", "window.next")
  const sidebar = sidebarOf(page)
  const card = page.locator("[data-next-card]")
  const task = sidebar.getByRole("option", { name: /^read one,/ })
  const menu = page.getByRole("menu", { name: "Task menu" })
  const make = menu.getByRole("menuitem", { name: "Make this Arc…" })

  // With no main Arc the folder is the first one's line alone, and the
  // menu has no row to make one (#3892).
  await expect(sidebar.locator("[data-new-arc=first]")).toHaveText("Arc")
  await task.click({ button: "right" })
  await expect(menu.getByRole("menuitem", { name: "Rename…" })).toBeVisible()
  await expect(make).toHaveCount(0)
  await page.keyboard.press("Escape")
  // Under the pointer the list takes no new line.
  await leaveSidebar(page)

  call(window, "agents.make_arc", {
    task: threadNamed(window, "chief")!.id,
    arc: true,
  })
  const fold = sidebar.locator("[data-arc-fold]")
  const add = sidebar.locator("[data-new-arc]")
  const lines = sidebar.locator("[data-arc]")
  await expect(fold).toBeVisible()
  await expect(add).toHaveCount(0)
  await fold.click()
  await expect(lines).toHaveCount(1)

  // Its page: what it hears, its name, what its first message is for.
  await add.click()
  await expect(card.getByText("New Arc that hears")).toBeVisible()
  await expect(
    card.getByRole("button", { name: "Project: Work" })
  ).toBeVisible()
  await expect(
    card.getByText("Named “Work arc” · leads the Tasks it starts")
  ).toBeVisible()
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "What should it watch and lead?"
  )
  await expect(add).toContainText("draft")
  await expect(add).toHaveAttribute("data-current", "true")
  // The draft is the folder's, and no open Pane's row beside it.
  const rows = sidebar.locator("[data-pane]")
  await expect(rows.filter({ hasText: "New Arc" })).toHaveCount(0)
  await leaveSidebar(page)
  await pictures(window, "next-arc-new")

  // The line goes back to the draft, and opens no second one.
  await task.click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await add.click()
  await expect(card.getByText("New Arc that hears")).toBeVisible()
  await expect(add).toContainText("draft")

  await box.fill("watch the pulls")
  await box.press("Enter")
  await leaveSidebar(page)
  await expect(lines).toHaveCount(2)
  await expect(lines.nth(1)).toContainText("Work arc")
  await expect(add).not.toContainText("draft")
  await expect(card.locator("header [data-slot=arc-orb]")).toBeVisible()
  const made = () => threadNamed(window!, "Work arc") as object | undefined
  expect(made()).toMatchObject({ kind: "arc" })

  // A Task, from its menu: what it will hear is asked in place.
  await task.click({ button: "right" })
  await make.click()
  await expect(
    menu.getByText("It moves into Arcs and keeps this chat.")
  ).toBeVisible()
  const go = menu.getByRole("menuitem", { name: "Make Arc" })
  await expect(go).toBeFocused()
  await page.waitForTimeout(300)
  await page.screenshot({ path: "test-results/next-arc-ask-1440-dark.png" })
  await menu.getByRole("menuitem", { name: "Hears: Work" }).click()
  const every = page.getByRole("menuitemradio", { name: "Every Project" })
  await expect(every).toBeVisible()
  await page.waitForTimeout(300)
  await page.screenshot({ path: "test-results/next-arc-choose-1440-dark.png" })
  await every.click()
  await expect(
    menu.getByRole("menuitem", { name: "Hears: Every Project" })
  ).toBeVisible()
  await go.click()
  await expect(menu).toBeHidden()
  await leaveSidebar(page)
  await expect(task).toHaveCount(0)
  await expect(lines).toHaveCount(3)

  // Its title's menu has the way back; the main Arc's has none.
  const title = card.locator("header").getByRole("button", { name: "read one" })
  await lines.filter({ hasText: "read one" }).click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await leaveSidebar(page)
  await title.click()
  await menu.getByRole("menuitem", { name: "Turn back into a Task" }).click()
  await expect(lines).toHaveCount(2)
  await expect(task).toBeVisible()

  // A line has the cards' menu, with what fits an Arc (#3924): the main
  // one is neither put away nor turned back.
  const own = page.getByRole("menu", { name: "Arc menu" })
  const row = (name: string) => own.getByRole("menuitem", { name })
  await lines.first().click({ button: "right" })
  await expect(row("Rename…")).toBeVisible()
  await expect(row("Archive")).toHaveCount(0)
  await expect(row("Turn back into a Task")).toHaveCount(0)
  await page.keyboard.press("Escape")
  await expect(own).toBeHidden()
  await lines.nth(1).click({ button: "right" })
  await expect(row("Turn back into a Task")).toBeVisible()
  await expect(row("Fork")).toHaveCount(0)
  await page.waitForTimeout(300)
  await page.screenshot({ path: "test-results/next-arc-menu-1440-dark.png" })
  await row("Rename…").click()
  // The field stands in the line.
  const field = sidebar.getByRole("textbox")
  await expect(field).toBeFocused()
  await page.screenshot({ path: "test-results/next-arc-name-1440-dark.png" })
  await field.fill("Pulls")
  await field.press("Enter")
  await expect(lines.nth(1)).toContainText("Pulls")
  await lines.nth(1).click({ button: "right" })
  await row("Archive").click()
  await leaveSidebar(page)
  await expect(lines).toHaveCount(1)
})

test("a first run is the first Arc's: its line alone, its draft in the card, and its first message makes the Project Arc it lives in, as the main Arc (#3892)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  const sidebar = sidebarOf(page)
  // The old window's first run is as it was: its first Pane, a New Task.
  await expect(sidebar.getByText("Add a project to start")).toBeVisible()
  await expect(page.getByRole("region", { name: "New Task" })).toBeVisible()
  // Come in before the new window drew, it gives way to the first Arc's
  // draft, and goes (#4031).
  window.banda("act", "window.next")
  const card = page.locator("[data-next-card]")
  const first = sidebar.locator("[data-new-arc=first]")
  await expect(first).toHaveText("Arc")
  await expect(sidebar.locator("[data-arc-fold]")).toHaveCount(0)
  await expect(sidebar.getByText("Add a project to start")).toHaveCount(0)
  // The card shows its draft at once, and the line goes to it.
  await expect(
    card.getByText(
      "Tell it what you work on. It starts Tasks, leads them, and tells you here."
    )
  ).toBeVisible()
  await expect(first).toHaveAttribute("data-current", "true")
  // Its draft is the line's, and no open Pane's row beside it.
  const rows = sidebar.locator("[data-pane]")
  await expect(rows.filter({ hasText: "Arc" })).toHaveCount(0)
  await expect(card.getByRole("region", { name: "Arc" })).toBeVisible()
  await expect(page.getByRole("region", { name: "New Task" })).toHaveCount(0)
  const box = card.getByRole("textbox", { name: /^Message to / })
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "Write to Arc. It can start Tasks and lead them"
  )
  await leaveSidebar(page)
  await pictures(window, "next-arc-first")

  await box.fill("I build a landing page")
  await box.press("Enter")
  await expect(card.getByText("You said: I build a landing page")).toBeVisible()
  // Made, it is the main Arc: its line, and a folder with New Arc under it.
  const lines = sidebar.locator("[data-arc]")
  await expect(lines).toHaveCount(1)
  await expect(lines.first()).toContainText("Arc")
  await expect(first).toHaveCount(0)
  await expect(sidebar.locator("[data-arc-fold]")).toBeVisible()
  // It lives in the Project "Arc", trusted.
  const { ok: projects } = JSON.parse(window.banda("call", "projects.list"))
  expect(projects).toContainEqual(
    expect.objectContaining({ name: "Arc", trusted: true })
  )
  const { ok } = JSON.parse(
    window.banda("call", "agents.tasks", "--project", projectId(window, "Arc"))
  )
  expect(ok.tasks).toEqual([
    expect.objectContaining({ title: "Arc", kind: "arc" }),
  ])
  await leaveSidebar(page)
  await pictures(window, "next-arc-first-sent")
})

test("with Tasks and no Arc, the first Arc is the folder's one line, and its draft opens from it, not by itself (#3892)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  await firstThread(page)
  await send(window, "read one")
  window.banda("act", "window.next")
  const sidebar = sidebarOf(page)
  const card = page.locator("[data-next-card]")
  const first = sidebar.locator("[data-new-arc=first]")
  const words = card.getByText(
    "Tell it what you work on. It starts Tasks, leads them, and tells you here."
  )
  await expect(first).toHaveText("Arc")
  await expect(
    sidebar.getByRole("option", { name: /^read one,/ })
  ).toBeVisible()
  await expect(words).toHaveCount(0)
  await leaveSidebar(page)
  await pictures(window, "next-arc-nomain")

  await first.click()
  await expect(words).toBeVisible()
  await expect(first).toHaveAttribute("data-current", "true")
  await leaveSidebar(page)
  await pictures(window, "next-arc-nomain-open")
})
