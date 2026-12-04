/**
 * The sidebar lists the open Panes that are no Task's (ADR 0143, decision
 * 3): in a last section, "Panes", which closes the Inbox.
 */
import { expect, test } from "@playwright/test"
import {
  firstThread,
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
  await expect(sidebar.getByText("Panes· 2")).toBeVisible()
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
