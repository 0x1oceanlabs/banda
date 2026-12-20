import { expect, test } from "@playwright/test"
import { cardTask, startWindow, type Window } from "./window"

// The offer to turn pushes on, in a wide browser tab at a door: one card
// in the bell, over Quiet, while pushes are off here, and none in the
// sidebar (Roma, 2026-12-20, #4596). A phone's stands over its list.

let window: Window
test.afterEach(async () => window?.close())

test("a wide tab offers pushes in the bell's card, not in the sidebar, and Not now puts it aside", async () => {
  test.skip(
    test.info().project.metadata.door !== true,
    "a browser's pushes: the desktop's app takes none"
  )
  window = await startWindow()
  const { page } = window
  // A headless browser has said no to notifications: this one has not
  // been asked yet, as a Person's browser at first.
  await page.addInitScript(() =>
    Object.defineProperty(Notification, "permission", { get: () => "default" })
  )
  await page.reload()
  await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const bell = page
    .getByRole("banner")
    .getByRole("button", { name: "Notifications" })
  const card = page.getByRole("dialog", { name: "Notifications" })
  const pushes = page.getByRole("region", { name: "Pushes" })

  // None in the sidebar; the bell's card has it first, over Quiet.
  await expect(pushes).toHaveCount(0)
  await bell.click()
  // `ask`: a door's page is a secure context, so it may ask; the card
  // opens on Quiet's switch, so no key puts pushes aside by chance.
  await expect(pushes).toHaveAttribute("data-push-ask", "ask")
  await expect(pushes).toContainText("Get a push when an Agent calls you")
  await expect(card.getByRole("switch", { name: "Quiet" })).toBeFocused()
  await expect(card.getByRole("button", { name: "Turn on" })).toBeVisible()
  await page.screenshot({ path: "test-results/push-bell.png" })

  // Not now: gone, and still gone as the card opens again; this device
  // keeps it aside (`later` in push.ts).
  await card.getByRole("button", { name: "Not now" }).click()
  await expect(pushes).toHaveCount(0)
  await expect(card.getByRole("region", { name: "Quiet" })).toBeVisible()
  await page.keyboard.press("Escape")
  await bell.click()
  await expect(card.getByRole("region", { name: "Quiet" })).toBeVisible()
  await expect(pushes).toHaveCount(0)
})
