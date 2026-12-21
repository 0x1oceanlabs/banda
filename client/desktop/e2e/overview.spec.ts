/** Overview shows Tasks, with their Panes, across saved workspaces. */
import { expect, test } from "@playwright/test"
import { cardTask, cardTab, nextCard, startWindow, type Window } from "./window"

let window: Window
test.afterEach(async () => {
  await window?.close()
})

test("Overview searches Task titles and tabs, takes the arrows and returns to a live Task on Enter", async () => {
  window = await startWindow()
  const { page } = window
  await cardTask(window, "first stop")
  await page.keyboard.press("Alt+KeyE")
  await expect(cardTab(page, "Work")).toBeVisible()
  const { composer } = await cardTask(window, "second stop")
  await composer.fill("half a thought")
  const overview = page.getByRole("dialog", {
    name: "Overview of every window",
  })
  const cards = overview.locator("[data-overview-card]")
  const find = overview.getByRole("textbox", { name: "Find a Task or a Pane" })
  await page.keyboard.press("Alt+KeyO")
  await expect(find).toBeFocused()
  await expect(cards).toHaveCount(2)
  await find.fill("no such task")
  await expect(overview.getByText("Nothing open by that name")).toBeVisible()
  await find.fill("work")
  await expect(cards).toHaveCount(1)
  await expect(cards).toContainText("first stop")
  await find.fill("stop")
  await find.press("ArrowRight")
  await expect(cards.nth(1)).toHaveAttribute("aria-current", "true")
  await page.setViewportSize({ width: 728, height: 660 })
  await expect(cards.nth(1)).toBeInViewport()
  await find.press("Escape")
  await expect(overview).toBeHidden()
  await expect(composer).toHaveText("half a thought")
  await page.keyboard.press("Alt+KeyO")
  await find.fill("FIRST STOP")
  await find.press("Enter")
  await expect(overview).toBeHidden()
  await expect(nextCard(page).getByText("You said: first stop")).toBeVisible()
  await expect(cardTab(page, "Work")).toBeVisible()
})
