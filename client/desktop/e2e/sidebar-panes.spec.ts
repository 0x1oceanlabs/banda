/**
 * The sidebar lists the open Panes that are no Task's (ADR 0143, decision
 * 3): in a last section, "Panes", which closes the Inbox.
 */
import { expect, test } from "@playwright/test"
import {
  firstThread,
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
  window = await startWindow({ old: true })
  const { page } = window
  const { composer } = await firstThread(page)
  const sidebar = sidebarOf(page)
  const panes = sidebar.locator("[data-pane]")
  // A Task not started is a Pane still, with its kind's name.
  await expect(panes).toHaveCount(1)
  await expect(panes).toHaveText(/New Task/)

  // Started, it is a Task's row, and a Pane's no more.
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  await expect(sidebar.getByRole("option", { name: /hello/ })).toBeVisible()
  await expect(panes).toHaveCount(0)

  // A terminal and Files, opened by the Person, stand in "Panes" in the
  // Strip's order, under a head with their count; the one in focus shows.
  await openTerminal(page)
  await openNew(page, "Files")
  await expect(panes).toHaveCount(2)
  // As its tile is called: what the shell says it runs, not its kind.
  const terminal = await panes.nth(0).getAttribute("data-pane")
  await expect(
    page.locator(`section[data-tile="${terminal}"]`)
  ).toHaveAccessibleName(await panes.nth(0).locator("span").first().innerText())
  await expect(sidebar.getByText("Panes · 2")).toBeVisible()
  await expect(panes.nth(1)).toHaveAttribute("data-current", "true")

  // A row goes to its Pane where it stands, and opens no other.
  const tiles = page.locator("section[data-tile]:not([aria-hidden=true] *)")
  const count = await tiles.count()
  await panes.nth(0).click()
  await expect(
    page.locator('section[data-tile][data-focused="true"]')
  ).toHaveAttribute("data-tile", terminal!)
  await expect(panes.nth(0)).toHaveAttribute("data-current", "true")
  await expect(tiles).toHaveCount(count)

  // Closed, it leaves the list.
  await page.keyboard.press("Alt+KeyW")
  await expect(panes).toHaveCount(1)

  // The other tabs list no Pane.
  await sidebar.getByRole("tab", { name: /Working/ }).click()
  await expect(panes).toHaveCount(0)
})

/** Tells the engine what the Pane `pane` says it shows, as a client does. */
function namePane(window: Window, pane: string, named: object | null) {
  return window.asWindow("workspaces.name_pane", { pane, named })
}

/** What the engine keeps of what the Pane `id` said it shows. */
async function keptName(window: Window, id: string) {
  type Kept = { columns: { panes: { id: string; named?: unknown }[] }[] }
  const listed = await window.asWindow("workspaces.list")
  const { workspaces } = listed as { workspaces: Kept[] }
  const panes = workspaces.flatMap((w) => w.columns.flatMap((c) => c.panes))
  return panes.find((pane) => pane.id === id)?.named ?? null
}

test("what a Pane says it shows is its own by the engine, and names it where it says nothing (ADR 0143, decision 5)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  await firstThread(page)
  const sidebar = sidebarOf(page)
  const focused = page.locator('section[data-tile][data-focused="true"]')
  const task = (await focused.getAttribute("data-tile"))!

  // A terminal says what its shell runs: the engine keeps it once it has
  // stood, as its row and its tile say it.
  await openTerminal(page)
  const terminal = (await focused.getAttribute("data-tile"))!
  expect(terminal).not.toBe(task)
  await expect
    .poll(() => keptName(window, terminal), { timeout: 15_000 })
    .not.toBeNull()
  const { title } = (await keptName(window, terminal)) as { title: string }
  await expect(sidebar.locator(`[data-pane="${terminal}"]`)).toContainText(
    title
  )

  // A Pane that says nothing here is called as the engine keeps it, in
  // the list and on its tile; with none kept, by its kind again.
  const row = sidebar.locator(`[data-pane="${task}"]`)
  await expect(row).toHaveText(/New Task/)
  const named = { title: "Said elsewhere", detail: "by another client" }
  await namePane(window, task, named)
  await expect(row).toContainText("Said elsewhere")
  await expect(row).toContainText("by another client")
  await expect(
    page.locator(`section[data-tile="${task}"]`)
  ).toHaveAccessibleName("Said elsewhere")
  await namePane(window, task, null)
  await expect(row).toHaveText(/New Task/)
  expect(await keptName(window, task)).toBeNull()
})

test("a Group's Panes stand with its Task: rows under its card while it is in focus, icons on it else (ADR 0143, decision 3)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  const { composer, thread } = await firstThread(page)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  // The reply starts with “You said: ”, so a fence cannot.
  await composer.fill("Some code:\n\n```bash\necho hi\n```")
  await composer.press("Enter")
  const card = list.locator("[data-card]")
  await expect(card).toHaveCount(1)

  // Run opens a terminal in the Task's Group, with the focus: it is a row
  // under the Task's card, and none of "Panes".
  await thread
    .locator("[data-quotable] [data-streamdown=code-block]")
    .getByRole("button", { name: "Run", exact: true })
    .click()
  const focused = page.locator('section[data-tile][data-focused="true"]')
  await expect(
    focused.getByRole("region", { name: "Terminal screen" })
  ).toBeVisible()
  const terminal = (await focused.getAttribute("data-tile"))!
  const row = list.locator(`[data-pane="${terminal}"]`)
  await expect(row).toBeVisible()
  await expect(list.locator('[data-place="Panes"]')).toHaveCount(0)
  await expect(card.locator("[data-pane-icon]")).toHaveCount(0)

  // A terminal the Person opens by a key stands beside the Group, and in
  // "Panes" (ADR 0134); the focus there, the Task's Pane is an icon on
  // its card, and its row is gone.
  await page.keyboard.press("Control+Alt+Enter")
  await expect(focused).not.toHaveAttribute("data-tile", terminal)
  const icon = card.locator(`[data-pane-icon="${terminal}"]`)
  await expect(icon).toBeVisible()
  await expect(row).toHaveCount(0)
  await expect(list.locator('[data-place="Panes"] [data-pane]')).toHaveCount(1)

  // The card brings its Task into focus. Its Group's Pane is a row under
  // it again once the pointer leaves the list: none comes in under it
  // (ADR 0098, decision 6); and the row goes to its Pane.
  await card.click()
  await expect(focused).toHaveAttribute(
    "data-tile",
    (await thread.getAttribute("data-tile"))!
  )
  await expect(icon).toBeVisible()
  await leaveSidebar(page)
  await expect(row).toBeVisible()
  await expect(icon).toHaveCount(0)
  await row.click()
  await expect(focused).toHaveAttribute("data-tile", terminal)
})

test("a Pane's row closes it by its ×, and a right click or Shift+F10 opens its header's own menu (ADR 0143, decision 3)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  await firstThread(page)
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
  await sidebar.getByRole("tab", { name: /^Inbox/ }).focus()
  await page.keyboard.press("Tab")
  await expect(sidebar.getByRole("listbox")).toBeFocused()
  await page.keyboard.press("End")
  await expect(panes.first()).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Shift+F10")
  await expect(menu).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(menu).toHaveCount(0)
  await leaveSidebar(page)

  // A Pane on another workspace: its menu acts on it, not on the one in
  // focus here.
  await openTerminal(page)
  await expect(panes).toHaveCount(2)
  const there = await panes.nth(1).getAttribute("data-pane")
  await panes.nth(1).click({ button: "right" })
  await menu.getByRole("menuitem", { name: "To a new workspace" }).click()
  const two = page.getByRole("button", { name: "Workspace 2" })
  await expect(two).toHaveAttribute("aria-current", "true")
  await page.getByRole("button", { name: "Workspace 1" }).click()
  const here = page.locator(
    'section[data-tile][data-focused="true"]:not([aria-hidden=true] *)'
  )
  await expect(here).not.toHaveAttribute("data-tile", there!)
  const stays = await here.getAttribute("data-tile")
  await panes.nth(1).click({ button: "right" })
  await menu.getByRole("menuitem", { name: /^Close/ }).click()
  await expect(page.locator(`section[data-tile="${there}"]`)).toHaveCount(0)
  await expect(page.locator(`section[data-tile="${stays}"]`)).toHaveCount(1)
})
