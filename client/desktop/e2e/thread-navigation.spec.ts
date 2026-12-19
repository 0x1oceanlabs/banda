import { expect, test } from "@playwright/test"
import {
  cardTask,
  firstThread,
  lineOf,
  startWindow,
  type Window,
} from "./window"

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

test("finishing work keeps the reader's place and a draft belongs to its Task", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window, "toil 5")
  const view = card.locator("[data-slot=message-scroller-viewport]")
  const history = view.getByRole("button", { name: /^Worked for/ }).first()
  await expect(history).toBeVisible()
  await page.setViewportSize({ width: 1440, height: 540 })
  await composer.fill("toil 32 paced")
  await composer.press("Enter")
  await expect(view.getByText(/^Call 7 is done/)).toBeVisible()
  await view.hover()
  await page.mouse.wheel(0, -4000)
  await expect(history).toBeInViewport({ ratio: 1 })
  await history.press("Enter")
  await expect(history).toHaveAttribute("aria-expanded", "true")
  const end = card.getByRole("button", { name: "Scroll to end" })
  await expect(end).toHaveAttribute("data-active", "true")
  await expect(
    card.getByRole("button", { name: "Stop", exact: true })
  ).toBeVisible()
  const top = (await history.boundingBox())!.y

  // Let the turn finish without touching the keyboard or the scroller.
  await expect(view.getByText("The work of 32 calls is done.")).toBeVisible()
  await expect(
    card.getByRole("button", { name: "Send", exact: true })
  ).toBeVisible()
  await expect(history).toBeFocused()
  await expect(history).toHaveAttribute("aria-expanded", "true")
  expect(Math.abs((await history.boundingBox())!.y - top)).toBeLessThan(1)
  await end.click()
  await expect
    .poll(() =>
      view.evaluate((el) => el.scrollHeight - el.clientHeight - el.scrollTop)
    )
    .toBeLessThan(1)

  await composer.fill("Check the last change")
  const other = await cardTask(window, "A different Task")
  await expect(other.composer).toHaveText("")
  await lineOf(page, "toil 5").click()
  await expect(composer).toHaveText("Check the last change")
})
