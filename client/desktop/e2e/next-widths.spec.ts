/**
 * The set widths of the new window's two borders (#2742, row 53; #3860):
 * the Agent's column's and the sidebar's hold at them while dragged, show
 * them as dots, and a key steps the Agent's round them. Its pictures are
 * `next-widths-*.png`, in the dark and the light.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  firstThread,
  GLASS,
  startWindow,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** The window's picture, in the light and the dark. */
async function shoot(name: string) {
  const { page, dir } = window
  wallpaper(dir)
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(
      join(dir, "config/look.toml"),
      `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
    )
    const html = expect(page.locator("html"))
    await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
    // The desk's picture paints a frame after the look comes.
    await page.waitForTimeout(250)
    await page.screenshot({
      path: `test-results/next-widths-${name}-${mode}.png`,
    })
  }
}

/** Takes hold of a border, and says how to bring the pointer to `x`. */
async function hold(edge: Locator) {
  const { page } = window
  const box = (await edge.boundingBox())!
  const from = box.x + box.width / 2
  const y = box.y + box.height / 2
  await page.mouse.move(from, y)
  await page.mouse.down()
  // Where the width ends is a pixel or two left of the hand's middle.
  return (by: number) => page.mouse.move(from + by, y, { steps: 6 })
}

test("the border between the Agent and the panel holds at 1/3, 1/2 and 2/3 of the card, shows them while it is dragged, and Alt+R steps round them (#3860)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello")
  await composer.press("Enter")
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 900 })
  const card = page.locator("[data-next-card]")
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files" }).click()
  const border = card.getByRole("separator", { name: "The Agent's width" })
  await expect(border).toBeVisible()
  const marks = card.locator("[data-width-marks]")
  const held = marks.locator("[data-held]")
  const size = () =>
    card.evaluate((element) => ({
      whole: element.clientWidth,
      agent: parseFloat(getComputedStyle(element).gridTemplateColumns),
    }))
  const share = async () => {
    const { whole, agent } = await size()
    return Math.round((agent / whole) * 100)
  }
  await expect(marks).toHaveCount(0)

  // Ten pixels short of a half it is at the half, and says so.
  const { whole, agent } = await size()
  let to = await hold(border)
  await to(whole / 2 - 10 - agent)
  await expect(marks).toHaveAttribute("data-width-marks", "shown")
  await expect(marks.locator("span").last()).toHaveText("1/2")
  await expect(held).toHaveCount(1)
  expect(await share()).toBe(50)
  await shoot("held")
  // Forty past it, it is where the hand is, and says its share.
  await to(whole / 2 + 80 - agent)
  await expect(held).toHaveCount(0)
  await expect(marks.locator("span").last()).toHaveText("57%")
  await shoot("between")
  // Esc puts it back as it was; let go at the half, it stays there.
  await page.keyboard.press("Escape")
  await page.mouse.up()
  await expect(marks).toHaveAttribute("data-width-marks", "gone")
  expect((await size()).agent).toBeCloseTo(agent, 0)
  to = await hold(border)
  await to(whole / 2 - 10 - agent)
  await page.mouse.up()
  await expect(marks).toHaveAttribute("data-width-marks", "gone")
  await expect.poll(share).toBe(50)
  // The engine keeps it: the page built anew draws it.
  await page.reload()
  await expect.poll(share).toBe(50)

  // Alt+R goes round, and Alt+Shift+R back, the focus in the panel or
  // in the Agent; the set widths show for a moment.
  await expect(marks).toHaveCount(0)
  await page.keyboard.press("Alt+KeyR")
  await expect(marks).toHaveAttribute("data-width-marks", "shown")
  await expect(marks.locator("span").last()).toHaveText("2/3")
  await expect.poll(share).toBe(67)
  await expect(marks).toHaveAttribute("data-width-marks", "gone")
  await page.keyboard.press("Alt+KeyR")
  await expect.poll(share).toBe(33)
  await page
    .getByRole("textbox", { name: "Message to Fake AI" })
    .locator("visible=true")
    .click()
  await page.keyboard.press("Alt+Shift+KeyR")
  await expect.poll(share).toBe(67)
  await page.keyboard.press("Alt+Shift+KeyR")
  await expect.poll(share).toBe(50)

  // A click that shakes moves nothing, however near a set width it is.
  to = await hold(border)
  await to(2)
  await page.mouse.up()
  expect(await share()).toBe(50)
  await expect(marks).toHaveAttribute("data-width-marks", "gone")

  // A Pane over the whole window leaves no border to see, nor does the
  // panel hidden: the key moves nothing unseen.
  await page.keyboard.press("Alt+Shift+KeyF")
  await expect(border).toHaveCount(0)
  await page.keyboard.press("Alt+KeyR")
  await page.keyboard.press("Alt+Shift+KeyF")
  await expect(border).toBeVisible()
  expect(await share()).toBe(50)
  await card.getByRole("button", { name: "Hide the side panel" }).click()
  await expect(border).toHaveCount(0)
  await page.keyboard.press("Alt+KeyR")
  await card.getByRole("button", { name: "Show the side panel" }).click()
  await expect.poll(share).toBe(50)
})

test("the new window's sidebar holds at 220, 284 and 340 px, shows them while it is dragged, and past its least still hides (#3860)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello")
  await composer.press("Enter")
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 900 })
  const edge = page.getByRole("separator", { name: "Sidebar width" })
  await expect(edge).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const width = async () => Math.round((await sidebar.boundingBox())!.width)
  const marks = page.locator("[data-width-marks]")
  const says = marks.locator("span").last()
  await expect.poll(width).toBe(256)

  let to = await hold(edge)
  await to(20)
  await expect(says).toHaveText("284 px")
  await expect(marks.locator("[data-held]")).toHaveCount(1)
  await shoot("sidebar")
  await page.mouse.up()
  await expect(marks).toHaveAttribute("data-width-marks", "gone")
  await expect.poll(width).toBe(284)

  to = await hold(edge)
  await to(28)
  await expect(says).toHaveText("312 px")
  await to(45)
  await expect(says).toHaveText("340 px")
  await to(-220)
  await expect(says).toHaveText("Let go to hide")
  await page.mouse.up()
  await expect(sidebar).toHaveCount(0)
})
