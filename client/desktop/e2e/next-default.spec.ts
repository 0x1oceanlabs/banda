/**
 * The new window is the default (ADR 0188, decision 2, as Roma said on
 * 2026-12-17, #4057): a device that never chose draws it, and one that
 * chose keeps its choice across a start, the old window too. Its pictures
 * are `next-default-*.png`.
 */
import { expect, test } from "@playwright/test"
import { pictures, startWindow, type Window } from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** Closes the app alone: its folder stays, as the Person's does. Its start
 * went well, as the test says: closed within seconds of being drawn it
 * counts as one that broke, and after two Banda offers to open without the
 * workspaces in place of either window (ADR 0039). */
async function leave({ app, page }: Window): Promise<void> {
  await page.evaluate(() => localStorage.removeItem("banda.starts"))
  await app.close()
}

test("a device that never chose draws the new window; one that chose the old or the new keeps it when it starts again (#4057)", async () => {
  window = await startWindow({ next: true })
  const drawn = (shown: Window) => ({
    next: shown.page.locator("[data-next-side]"),
    old: shown.page.locator("[data-strip]").first(),
  })
  // Never chose: the new window, and Settings says it is the default.
  await expect(drawn(window).next).toBeVisible()
  await pictures(window, "next-default")
  await window.page.keyboard.press("Alt+Comma")
  const row = window.page.locator('[data-key="window-next"]')
  await expect(row).toContainText("It is the default now")
  await expect(row.getByRole("switch")).toHaveAttribute("aria-checked", "true")
  await pictures(window, "next-default-settings")

  // Chose the old window: it is kept, over the default, at the next start.
  window.banda("act", "window.next")
  await expect(drawn(window).next).toHaveCount(0)
  const { dir } = window
  await leave(window)
  window = await startWindow({ dir, next: true })
  await expect(drawn(window).old).toBeVisible()
  await expect(drawn(window).next).toHaveCount(0)
  await pictures(window, "next-default-old")

  // Chose the new one again: kept too.
  window.banda("act", "window.next")
  await expect(drawn(window).next).toBeVisible()
  await leave(window)
  window = await startWindow({ dir, next: true })
  await expect(drawn(window).next).toBeVisible()
})
