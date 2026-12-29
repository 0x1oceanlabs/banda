/**
 * The new window's three borders (#5717): the Agent's column's, the
 * sidebar's and the line between the split panel's two tiles go as far
 * as the hand and no further, with no set width to hold them and nothing
 * drawn over them. The card is half and half until its Person sizes it,
 * a double-click gives the half back, and what was sized is kept as a
 * share. A key still steps the Agent's width and a tile's height round
 * the set ones (#3860, #4201). Its pictures are `next-widths-*.png`, in
 * the dark and the light.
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

test("the border between the Agent and the panel stands at the half, goes as far as the hand with nothing drawn over it, keeps its share as the window grows and after a restart, and a double-click gives the half back; Alt+R steps round 1/3, 1/2 and 2/3 (#5717, #3860) and Alt+Ctrl+→ and ← step it wider and narrower (#4222)", async () => {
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
  const size = () =>
    card.evaluate((element) => ({
      whole: element.clientWidth,
      agent: parseFloat(getComputedStyle(element).gridTemplateColumns),
    }))
  const share = async () => {
    const { whole, agent } = await size()
    return Math.round((agent / whole) * 100)
  }
  // The grip starts at the grid line (#5092).
  const onLine = async () => {
    const line = await card.evaluate(
      (element) =>
        element.getBoundingClientRect().left +
        element.clientLeft +
        parseFloat(getComputedStyle(element).gridTemplateColumns)
    )
    const grip = (await border.boundingBox())!
    expect(Math.abs(grip.x - line)).toBeLessThan(1)
  }

  // Nobody sized it yet: the two sides have half each.
  const { whole, agent } = await size()
  expect(Math.abs(agent - whole / 2)).toBeLessThan(1)
  await onLine()
  await shoot("half")

  // Dragged, it is where the hand is at every move, and nothing is drawn
  // over it: no dots, no tag.
  let to = await hold(border)
  for (const by of [-20, -47, -90]) {
    await to(by)
    expect(Math.abs((await size()).agent - (agent + by))).toBeLessThan(2)
  }
  await shoot("dragged")
  // Esc puts it back as it was.
  await page.keyboard.press("Escape")
  await page.mouse.up()
  expect((await size()).agent).toBeCloseTo(agent, 0)
  // Ten pixels short of a third it stays ten pixels short: no set width
  // holds it. Let go, it stays where the hand left it.
  const short = whole / 3 + 10
  to = await hold(border)
  await to(short - agent)
  expect(Math.abs((await size()).agent - short)).toBeLessThan(2)
  await page.mouse.up()
  await expect
    .poll(async () => Math.abs((await size()).agent - short))
    .toBeLessThan(2)
  await onLine()
  // It is kept as a share of the card: the window wider, it is the same
  // share, and the engine keeps it, so the page built anew draws it.
  const kept = short / whole
  const off = async () => {
    const now = await size()
    return Math.abs(now.agent / now.whole - kept)
  }
  await page.setViewportSize({ width: 1800, height: 900 })
  await expect.poll(off).toBeLessThan(0.002)
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.reload()
  await expect(border).toBeVisible()
  await expect.poll(off).toBeLessThan(0.002)

  // A double-click gives the half back.
  await border.dblclick()
  await expect.poll(share).toBe(50)

  // Alt+R goes round, and Alt+Shift+R back, the focus in the panel or
  // in the Agent; nothing shows over the border for it.
  await page.keyboard.press("Alt+KeyR")
  await expect.poll(share).toBe(67)
  await onLine()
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

  // A click that shakes moves nothing.
  to = await hold(border)
  await to(2)
  await page.mouse.up()
  expect(await share()).toBe(50)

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

test("the new window's sidebar goes as far as the hand with nothing drawn over it, a double-click gives 256 px back, and past its least it still hides (#5717)", async () => {
  window = await startWindow()
  const { page } = window
  await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const edge = page.getByRole("separator", { name: "Sidebar width" })
  await expect(edge).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const width = async () => Math.round((await sidebar.boundingBox())!.width)
  await expect.poll(width).toBe(256)

  // Narrowing the window removes the handle under the hand. Its
  // preview and the drag mark must go with it (#5054).
  let to = await hold(edge)
  await to(20)
  await expect.poll(width).toBe(276)
  await expect(page.locator("html")).toHaveAttribute("data-drag", "width")
  await page.setViewportSize({ width: 490, height: 760 })
  await expect(edge).toHaveCount(0)
  await expect(page.locator("html")).not.toHaveAttribute("data-drag")
  await page.mouse.up()
  await page.setViewportSize({ width: 1440, height: 900 })
  await expect(edge).toBeVisible()
  await expect.poll(width).toBe(256)

  // Where 284 px held it once, it is where the hand is, to the pixel,
  // and nothing is drawn over it.
  to = await hold(edge)
  for (const by of [20, 26, 31]) {
    await to(by)
    await expect.poll(width).toBe(256 + by)
  }
  await shoot("sidebar")
  await page.mouse.up()
  await expect.poll(width).toBe(287)
  // The page built anew draws it as wide.
  await page.reload()
  await expect(edge).toBeVisible()
  await expect.poll(width).toBe(287)

  // A double-click gives its own width back.
  await edge.dblclick()
  await expect.poll(width).toBe(256)

  // Past its least it is drawn faint, and let go there it hides.
  to = await hold(edge)
  await to(-220)
  await expect(sidebar.locator("> *").first()).toHaveCSS("opacity", "0.4")
  await page.mouse.up()
  await expect(sidebar).toHaveCount(0)
})

test("the line between the split panel's two tiles stands at the half, goes as far as the hand with nothing drawn over it, and Ctrl+Alt+Up and Down step the tile in focus round 1/3, 1/2 and 2/3 (#5717, #4201)", async () => {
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
  const rows = () =>
    card.evaluate((element) =>
      getComputedStyle(element).gridTemplateRows.split(" ").map(parseFloat)
    )
  const share = async () => {
    const [, up, , low] = await rows()
    return Math.round((up / (up + low)) * 100)
  }
  // Two tiles: half and half.
  expect(await share()).toBe(50)
  await shoot("tiles-half")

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

  // Ten pixels short of a third it is ten pixels short of it: the upper
  // tile is as high as the hand made it, and nothing is drawn over it.
  let to = await hold()
  await to(-third + 10)
  expect(Math.abs((await rows())[1] - (up - third + 10))).toBeLessThan(2)
  await shoot("tiles-dragged")
  // Esc puts it back as it was.
  await page.keyboard.press("Escape")
  await page.mouse.up()
  expect(await share()).toBe(50)
  // Let go, it stays there.
  to = await hold()
  await to(-third + 10)
  await page.mouse.up()
  await expect
    .poll(async () => Math.abs((await rows())[1] - (up - third + 10)))
    .toBeLessThan(2)
  // The engine keeps it: the page built anew draws it.
  await page.reload()
  await expect(line).toBeVisible()
  await expect
    .poll(async () => Math.abs((await rows())[1] - (up - third + 10)))
    .toBeLessThan(2)

  // The upper tile in focus: Ctrl+Alt+Down makes it taller, to the next
  // set height past where it is. The lower in focus: taller is the upper
  // one shorter.
  await upper.locator("[data-carries]").first().click()
  await page.keyboard.press("Control+Alt+ArrowDown")
  await expect.poll(share).toBe(50)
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
