/**
 * A Task's side chat in the new window (ADR 0209, #4912): opened from the
 * card's + and by `/side`, it is a tab of its Task's card whose Agent
 * knows the Task, and the Task hears none of it. Its pictures are
 * `next-side-chat-*.png`.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { cardTask, GLASS, startWindow, wallpaper, type Window } from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("a side chat opens as a tab of its Task's card, knows the Task, and leaves its chat and Task count unchanged", async () => {
  window = await startWindow()
  const { page, dir } = window
  await page.setViewportSize({ width: 1440, height: 900 })
  const { card, composer } = await cardTask(window, "remember apples")
  const logs = card.getByRole("log")
  await expect(logs.getByText("I will remember apples.")).toBeVisible()
  const lines = page.locator('[data-place]:not([data-key^="pane:"])')
  const listed = await lines.count()

  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Side chat" }).click()
  const tab = card.getByRole("tab", { name: "Side chat" })
  await expect(tab).toHaveAttribute("aria-selected", "true")
  const knows = card.getByText("Knows the Task up to here.", { exact: false })
  await expect(knows).toBeVisible()
  const side = card
    .locator("[data-tile]")
    .filter({ hasText: "Knows the Task up to here." })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(box).toBeFocused()
  await box.fill("what do you remember")
  await box.press("Enter")
  await expect(side.getByText("I remember: apples.")).toBeVisible()

  // From the Task's own box, its words go there too, and to the same one.
  await composer.first().click()
  await page.keyboard.type("/side what do you remember now")
  await page.keyboard.press("Enter")
  await expect(side.getByText("what do you remember now")).toBeVisible()
  await expect(side.getByText("I remember: apples.")).toHaveCount(2)
  await expect(card.getByRole("tab", { name: "Side chat" })).toHaveCount(1)
  // The Task's chat holds its two entries and no more.
  await expect(card.getByText("what do you remember")).toHaveCount(2)
  await expect(logs.first().getByText("what do you remember")).toHaveCount(0)
  await expect(lines).toHaveCount(listed)
  await expect(
    page
      .locator('[data-open-task][data-key^="pane:"]')
      .filter({ hasText: "Side chat" })
  ).toHaveCount(1)

  wallpaper(dir)
  for (const mode of ["light", "dark"] as const)
    for (const width of [1440, 728]) {
      writeFileSync(
        join(dir, "config/look.toml"),
        `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
      )
      await page.setViewportSize({ width, height: 900 })
      const html = expect(page.locator("html"))
      await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
      // The desk's picture paints a frame after the look comes.
      await page.waitForTimeout(300)
      await page.screenshot({
        path: `test-results/next-side-chat-${width}-${mode}.png`,
      })
    }
})
