/**
 * The set widths of the new window's two borders (#2742, row 53; #3860):
 * the Agent's column's and the sidebar's hold at them while dragged, show
 * them as dots, and a key steps the Agent's round them; so does the line
 * between the split panel's two tiles, by their heights (#4201). Its
 * pictures are `next-widths-*.png`, in the dark and the light.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import { cardTask, GLASS, startWindow, wallpaper, type Window } from "./window"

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

test("the border between the Agent and the panel holds at 1/3, 1/2 and 2/3 of the card, shows them while it is dragged, Alt+R steps round them (#3860) and Alt+Ctrl+→ and ← step it wider and narrower (#4222)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files" }).click()
  const border = card.getByRole("separator", { name: "The Agent's width" })
  await expect(border).toBeVisible()
  // The title takes its hover cue only on focus. The same Files tab
  // stays in front and changes its fill as the keys go across (#5092).
  const title = card.locator('[data-form="lead"] h2 [role="button"]')
  await title.hover()
  // Headless Electron can move a pointer without supporting hover CSS.
  const hover = await page.evaluate(() => matchMedia("(hover: hover)").matches)
  const arrow = title.locator("svg")
  const tab = card.locator('[data-tabs] [data-shown="true"]')
  const fill = () => tab.evaluate((el) => getComputedStyle(el).backgroundColor)
  await expect(arrow).toHaveCSS("opacity", "0")
  const active = await fill()
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(arrow).toHaveCSS("opacity", hover ? "1" : "0")
  await expect.poll(fill).not.toBe(active)
  await page.keyboard.press("Alt+ArrowRight")
  await expect(arrow).toHaveCSS("opacity", "0")
  await expect.poll(fill).toBe(active)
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
  // The grip starts at the grid line, the tag straddles it (#5092).
  const onLine = async () => {
    const line = await card.evaluate(
      (element) =>
        element.getBoundingClientRect().left +
        element.clientLeft +
        parseFloat(getComputedStyle(element).gridTemplateColumns)
    )
    const grip = (await border.boundingBox())!
    const tag = (await marks.locator("span").last().boundingBox())!
    expect(Math.abs(grip.x - line)).toBeLessThan(1)
    expect(Math.abs(tag.x + tag.width / 2 - line)).toBeLessThan(1)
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
  await onLine()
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
  await onLine()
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
  // Alt+Ctrl+→ and ← step it wider and narrower (#4222); where they stop
  // is `agentStep`'s test.
  for (const [key, want] of [
    ["Alt+Control+ArrowRight", 67],
    ["Alt+Control+ArrowLeft", 50],
    ["Alt+Control+ArrowLeft", 33],
    ["Alt+Control+ArrowRight", 50],
  ] as const) {
    await page.keyboard.press(key)
    await expect.poll(share, key).toBe(want)
  }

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
  await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const edge = page.getByRole("separator", { name: "Sidebar width" })
  await expect(edge).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const width = async () => Math.round((await sidebar.boundingBox())!.width)
  const marks = page.locator("[data-width-marks]")
  const says = marks.locator("span").last()
  await expect.poll(width).toBe(256)

  // Narrowing the window removes the handle under the hand. Its
  // preview and the drag mark must go with it (#5054).
  let to = await hold(edge)
  await to(20)
  await expect(says).toHaveText("284 px")
  await expect(page.locator("html")).toHaveAttribute("data-drag", "width")
  await page.setViewportSize({ width: 490, height: 760 })
  await expect(edge).toHaveCount(0)
  await expect(page.locator("html")).not.toHaveAttribute("data-drag")
  await page.mouse.up()
  await page.setViewportSize({ width: 1440, height: 900 })
  await expect(edge).toBeVisible()
  await expect.poll(width).toBe(256)

  to = await hold(edge)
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

test("the line between the split panel's two tiles holds at 1/3, 1/2 and 2/3 of the panel, shows them while it is dragged, and Ctrl+Alt+Up and Down step the tile in focus (#4201)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const plus = card.getByRole("button", { name: "Open beside the Agent" })
  for (const name of ["Files", "Browser"]) {
    await plus.click()
    await page.getByRole("menuitem", { name, exact: true }).click()
  }
  const upper = card.locator("[data-tabs='0']")
  const lower = card.locator("[data-tabs='1']")
  await expect(upper.locator("[data-carries]")).toHaveCount(2)
  // The Browser's tab carried below splits the panel in two.
  const web = upper.locator("[data-carries]").last()
  const from = (await web.boundingBox())!
  const floor = (await card.boundingBox())!
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
  await page.mouse.down()
  await page.mouse.move(floor.x + floor.width - 200, floor.y + 700, {
    steps: 8,
  })
  await page.mouse.up()
  await expect(lower.locator("[data-carries]")).toHaveCount(1)

  const line = card.getByRole("separator", { name: "The upper tile's height" })
  await expect(line).toBeVisible()
  const marks = card.locator("[data-width-marks]")
  const held = marks.locator("[data-held]")
  const says = marks.locator("span").last()
  const rows = () =>
    card.evaluate((element) =>
      getComputedStyle(element).gridTemplateRows.split(" ").map(parseFloat)
    )
  const share = async () => {
    const [, up, , low] = await rows()
    return Math.round((up / (up + low)) * 100)
  }
  expect(await share()).toBe(50)
  await expect(marks).toHaveCount(0)

  /** Takes hold of the line, and says how to bring the pointer `by` down. */
  const hold = async () => {
    const box = (await line.boundingBox())!
    const x = box.x + box.width / 2
    const y = box.y + box.height / 2
    await page.mouse.move(x, y)
    await page.mouse.down()
    return (by: number) => page.mouse.move(x, y + by, { steps: 6 })
  }
  const [, up, , low] = await rows()
  const third = (up + low) / 6

  // Ten pixels short of a third it is at the third, and the three show.
  let to = await hold()
  await to(-third + 10)
  await expect(marks).toHaveAttribute("data-width-marks", "shown")
  // Three dots and the tag.
  await expect(marks.locator("span")).toHaveCount(4)
  await expect(says).toHaveText("1/3")
  await expect(held).toHaveCount(1)
  expect(await share()).toBe(33)
  await shoot("tiles-held")
  // Esc puts it back as it was.
  await page.keyboard.press("Escape")
  await page.mouse.up()
  await expect(marks).toHaveAttribute("data-width-marks", "gone")
  expect(await share()).toBe(50)
  // Let go near 2/3, it stays there; then at the third.
  to = await hold()
  await to(third - 8)
  await expect(says).toHaveText("2/3")
  await page.mouse.up()
  await expect.poll(share).toBe(67)
  to = await hold()
  await to(-2 * third + 6)
  await expect(says).toHaveText("1/3")
  await page.mouse.up()
  await expect(marks).toHaveAttribute("data-width-marks", "gone")
  await expect.poll(share).toBe(33)
  await shoot("tiles-third")
  // The engine keeps it: the page built anew draws it.
  await page.reload()
  await expect.poll(share).toBe(33)

  // The upper tile in focus: Ctrl+Alt+Down makes it taller. The lower in
  // focus: taller is the upper one shorter.
  await upper.locator("[data-carries]").first().click()
  await page.keyboard.press("Control+Alt+ArrowDown")
  await expect.poll(share).toBe(50)
  await expect(says).toHaveText("1/2")
  await lower.locator("[data-carries]").first().click()
  await page.keyboard.press("Control+Alt+ArrowDown")
  await expect.poll(share).toBe(33)
  await page.keyboard.press("Control+Alt+ArrowUp")
  await expect.poll(share).toBe(50)
  await page.keyboard.press("Control+Alt+ArrowUp")
  await expect.poll(share).toBe(67)
  // A double-click gives halves back.
  await line.dblclick()
  await expect.poll(share).toBe(50)
})
