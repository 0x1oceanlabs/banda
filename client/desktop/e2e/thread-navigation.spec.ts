import { expect, test } from "@playwright/test"
import { firstThread, startWindow, type Window } from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("the Task card centres the end button on the chat, and reveals each edge separately", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  const { composer } = await firstThread(page)
  for (const word of ["earliest", "middle", "latest"]) {
    await composer.fill(word + "\n\n" + "A line of text.\n\n".repeat(15))
    await composer.press("Enter")
    await expect(
      page.locator("[data-quotable]").filter({ hasText: word })
    ).toHaveCount(1)
  }
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1430, height: 815 })
  const card = page.locator("[data-next-card]")
  const view = card.locator("[data-slot=message-scroller-viewport]")
  const end = card.locator("[data-slot=message-scroller-button]")
  const rail = card.getByRole("navigation", { name: "Your messages" })
  const bar = card.locator(
    "[data-slot=message-scroller] [data-slot=scroll-area-scrollbar]"
  )
  await expect(
    card.getByRole("complementary", { name: "Task details" })
  ).toBeVisible()
  await expect(rail).toHaveCSS("opacity", "0")
  await view.hover()
  await page.mouse.wheel(0, -450)
  await expect(bar).toHaveCSS("opacity", "1")
  await expect(rail).toHaveCSS("opacity", "0")
  await expect(end).toHaveAttribute("data-active", "true")
  await expect(end).toHaveCSS("background-clip", "border-box")
  const centre = async () => {
    const button = (await end.boundingBox())!
    const dock = (await card.locator("[data-chat]").last().boundingBox())!
    return Math.abs(button.x + button.width / 2 - dock.x - dock.width / 2)
  }
  await expect.poll(centre).toBeLessThan(1)
  await expect(bar).toHaveCSS("opacity", "0")
  const thumb = bar.locator("[data-slot=scroll-area-thumb]")
  await thumb.hover()
  await expect(bar).toHaveCSS("opacity", "1")
  const grip = (await thumb.boundingBox())!
  const before = await view.evaluate((el) => el.scrollTop)
  await page.mouse.down()
  await page.mouse.move(grip.x + grip.width / 2, grip.y - 20, { steps: 4 })
  await page.mouse.up()
  await page.mouse.move(0, 0)
  await expect(bar).toHaveCSS("opacity", "0")
  expect(await view.evaluate((el) => el.scrollTop)).toBeLessThan(before)
  const first = rail.getByRole("button", { name: /^earliest/ })
  expect((await rail.boundingBox())!.x).toBe((await view.boundingBox())!.x)
  await first.hover()
  await expect(rail).toHaveCSS("opacity", "1")
  await expect(bar).toHaveCSS("opacity", "0")
  await first.click()
  await page.mouse.move(0, 0)
  await expect(rail).toHaveCSS("opacity", "0")
  await expect(
    view.locator("[data-scroll-anchor=true]").first()
  ).toBeInViewport()
  await first.focus()
  await expect(rail).toHaveCSS("opacity", "1")
  await page.setViewportSize({ width: 390, height: 800 })
  await expect.poll(centre).toBeLessThan(1)
  await end.click()
  await expect(end).toHaveAttribute("data-active", "false")
})
