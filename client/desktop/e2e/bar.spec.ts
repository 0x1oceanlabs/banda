import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import { draftTask, sendAndLeave, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("the bar's middle counts who works and who waits while the sidebar is closed, and a card of the small inbox they open opens its Thread", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  const bar = page.getByRole("banner")
  // Its numbers first.
  const counts = bar.getByRole("button", { name: /^\d+ (at work|done)/ })
  await sendAndLeave(page, composer, "slow hello")
  // The sidebar shows the same, so the bar leaves it out.
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
  await expect(counts).toBeHidden()

  // Alt+A hides it.
  await page.keyboard.press("Alt+A")
  await expect(
    bar.getByRole("button", { name: "1 at work", exact: true })
  ).toBeVisible()
  const done = bar.getByRole("button", { name: "1 done" })
  await expect(done).toBeVisible()
  await page.screenshot({ path: "test-results/25-bar-counts.png" })

  await done.click()
  const row = page
    .getByRole("dialog", { name: "Inbox" })
    .getByRole("option", { name: /slow hello/ })
  await expect(row).toBeVisible()
  await page.screenshot({ path: "test-results/25-bar-counts-list.png" })
  await row.click()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  // Seen, it is counted no more; with nothing to count, the calm square
  // stays where the counts were.
  await expect(counts).toBeHidden()
  await expect(
    bar.getByRole("img", { name: "Nothing waits for you, nothing works" })
  ).toBeVisible()
})

test("the bar's widgets stand where look.toml's [bar] lists them, and an id it has no widget for is named at its line", async () => {
  window = await startWindow({
    look: '[bar]\ncenter = []\nright = ["sidebar.counts", "git.brnch"]\n',
  })
  const { page } = window
  await draftTask(window)
  const bar = page.getByRole("banner")
  await page.keyboard.press("Alt+A")
  // The counts' calm square stands on the right now, the middle empty.
  const calm = bar.getByRole("img", {
    name: "Nothing waits for you, nothing works",
  })
  await expect(calm).toBeVisible()
  const width = page.viewportSize()!.width
  expect((await calm.boundingBox())!.x).toBeGreaterThan(width * 0.75)
  await expect(
    bar.getByRole("status", {
      name: /^The look: .*look\.toml:3:1: bar\.right names "git\.brnch", and no module has that widget$/,
    })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/25-bar-widgets.png" })
})

test("with Alt held, the mouse moves a widget along the bar, and writes [bar] (ADR 0064)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/look.toml")
  const written = () => (existsSync(file) ? readFileSync(file, "utf8") : "")
  await draftTask(window)
  const bar = page.getByRole("banner")
  const mark = bar.getByRole("button", { name: /^Banda(:|$)/ })
  await page.keyboard.press("Alt+A")
  // A key waits for nothing: the Banda menu
  // that made Work is gone, its backdrop with it, before the mouse presses.
  await expect(page.locator('[data-slot="dialog-overlay"]')).toHaveCount(0)
  const calm = bar.getByRole("img", {
    name: "Nothing waits for you, nothing works",
  })
  await expect(calm).toBeVisible()
  const width = page.viewportSize()!.width
  const drag = async (what: Locator, x: number) => {
    const box = (await what.boundingBox())!
    const y = box.y + box.height / 2
    await page.keyboard.down("Alt")
    await page.mouse.move(box.x + box.width / 2, y)
    await page.mouse.down()
    await page.mouse.move(x, y, { steps: 12 })
    await page.mouse.up()
    await page.keyboard.up("Alt")
  }
  // The counts go from the middle to the right's end.
  await drag(calm, width - 6)
  await expect.poll(written).toMatch(/^center = \[\]$/m)
  await expect.poll(written).toMatch(/^right = \[.*"sidebar\.counts"\]$/m)
  await expect
    .poll(async () => (await calm.boundingBox())!.x)
    .toBeGreaterThan(width * 0.75)
  // Without Alt, a click is a click: the Mark shows the sidebar again.
  await mark.click()
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/26-bar-arranged.png" })
})
