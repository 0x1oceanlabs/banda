/**
 * The sidebar lists the open Panes that are no Task's (ADR 0143, decision
 * 3): in a last section, "Panes", which closes the Inbox.
 */
import type { Arranged } from "@banda/contract/workspaces"
import { expect, test } from "@playwright/test"
import {
  draftTask,
  leaveSidebar,
  openNew,
  openTerminal,
  sidebarOf,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("the open Panes that are no Task's close the Inbox, each stands once, and a row goes to its Pane (ADR 0143, decision 3)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  const sidebar = sidebarOf(page)
  const panes = sidebar.locator("[data-pane]")
  // A Task not started is a Pane still, with its kind's name, once
  // something is in it (#5795).
  await expect(panes).toHaveCount(0)
  await composer.fill("hel")
  await expect(panes).toHaveCount(1)
  await expect(panes).toHaveText(/New/)

  // Started, it is a Task's row, and a Pane's no more.
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  await expect(sidebar.getByRole("option", { name: /hello/ })).toBeVisible()
  await expect(panes).toHaveCount(0)

  // A terminal and Files, opened by the Person, stand in "Panes" in the
  // order they opened, under a head with their count; the one in focus shows.
  await openTerminal(page)
  await openNew(page, "Files")
  await expect(panes).toHaveCount(2)
  // As its tile is called: what the shell says it runs, not its kind.
  const terminal = (await panes.nth(0).getAttribute("data-pane"))!
  await expectTerminalName(window, terminal)
  await expect(sidebar.getByText("Panes · 2")).toBeVisible()
  await expect(panes.nth(1)).toHaveAttribute("data-current", "true")

  // A row goes to its Pane where it stands, and opens no other.
  const tiles = page.locator("section[data-tile]:not([aria-hidden=true] *)")
  const count = await tiles.count()
  await panes.nth(0).click()
  await expect(
    page.locator('section[data-tile][data-focused="true"]')
  ).toHaveAttribute("data-tile", terminal)
  await expect(panes.nth(0)).toHaveAttribute("data-current", "true")
  await expect(tiles).toHaveCount(count)

  // Closed, it leaves the list.
  await page.keyboard.press("Alt+KeyW")
  await expect(panes).toHaveCount(1)
})

/** Tells the engine what the Pane `pane` says it shows, as a client does. */
function namePane(window: Window, pane: string, named: object | null) {
  return window.asWindow("workspaces.name_pane", { pane, named })
}

/** What the engine keeps of what the Pane `id` said it shows. */
async function keptName(window: Window, id: string) {
  const listed = await window.asWindow("workspaces.list")
  const { workspaces } = listed as Arranged
  const panes = workspaces.flatMap((w) => w.columns.flatMap((c) => c.panes))
  return panes.find((pane) => pane.id === id)?.named ?? null
}

// Until the shell speaks the row may still say "Terminal" (#5096).
async function expectTerminalName(window: Window, id: string) {
  const { page } = window
  await expect.poll(() => keptName(window, id)).not.toBeNull()
  const { title } = (await keptName(window, id))!
  const row = sidebarOf(page).locator(`[data-pane="${id}"]`)
  await expect(row.locator("span").first()).toHaveText(title)
  await expect(page.locator(`section[data-tile="${id}"]`)).toHaveAttribute(
    "aria-label",
    title
  )
}

test("what a Pane says it shows is its own by the engine, and names it where it says nothing (ADR 0143, decision 5)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("words")
  const sidebar = sidebarOf(page)
  const focused = page.locator('section[data-tile][data-focused="true"]')
  const task = (await focused.getAttribute("data-tile"))!

  // A terminal says what its shell runs: the engine keeps it once it has
  // stood, as its row and its tile say it.
  await openTerminal(page)
  const terminal = (await focused.getAttribute("data-tile"))!
  expect(terminal).not.toBe(task)
  await expectTerminalName(window, terminal)

  // A Pane that says nothing here is called as the engine keeps it, in
  // the list and on its tile; with none kept, by its kind again.
  const row = sidebar.locator(`[data-pane="${task}"]`)
  await expect(row).toHaveText(/New/)
  const named = { title: "Said elsewhere", detail: "by another client" }
  await namePane(window, task, named)
  await expect(row).toContainText("Said elsewhere")
  await expect(row).toContainText("by another client")
  await expect(page.locator(`section[data-tile="${task}"]`)).toHaveAttribute(
    "aria-label",
    "Said elsewhere"
  )
  await namePane(window, task, null)
  await expect(row).toHaveText(/New/)
  expect(await keptName(window, task)).toBeNull()
})

test("a Pane's row closes it by its ×, and a right click or Shift+F10 opens its header's own menu (ADR 0143, decision 3)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("words")
  const sidebar = sidebarOf(page)
  const panes = sidebar.locator("[data-pane]")
  await openTerminal(page)
  await openNew(page, "Files")
  await expect(panes).toHaveCount(3)
  const files = panes.nth(2)
  const gone = await files.getAttribute("data-pane")

  // A right click opens the menu its header's button opens, with its rows.
  await files.click({ button: "right" })
  const menu = page.getByRole("menu", { name: "Pane menu" })
  await expect(menu).toBeFocused()
  await expect(menu.getByRole("menuitem", { name: /^Close/ })).toBeVisible()
  await expect(menu.getByRole("menuitem", { name: /^Zoom/ })).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(menu).toHaveCount(0)

  // Its Close closes that Pane, wherever the focus is.
  const terminal = await panes.nth(1).getAttribute("data-pane")
  await panes.nth(1).click({ button: "right" })
  await menu.getByRole("menuitem", { name: /^Close/ }).click()
  await expect(page.locator(`section[data-tile="${terminal}"]`)).toHaveCount(0)
  await expect(panes).toHaveCount(2)

  // The × shows under the pointer alone, and closes its row's Pane.
  const close = sidebar.locator("[data-pane-close]")
  await expect(close.first()).toBeHidden()
  await sidebar.locator("[data-pane-row]").nth(1).hover()
  await expect(close.nth(1)).toBeVisible()
  await close.nth(1).click()
  await expect(page.locator(`section[data-tile="${gone}"]`)).toHaveCount(0)
  await expect(panes).toHaveCount(1)

  // Shift+F10 on the row picked opens the same menu.
  await sidebar.getByRole("listbox").focus()
  await page.keyboard.press("End")
  await expect(panes.first()).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Shift+F10")
  await expect(menu).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(menu).toHaveCount(0)
  await leaveSidebar(page)
})
