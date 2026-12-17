/**
 * The new window's Bar is arranged in place (#3920; #2742, rows 32 to 34,
 * 49 and 58): Edit bar by a right-click or by a widget dragged with no
 * key, its tray, and what it writes. Its pictures are `next-bar-edit-*.png`
 * and `next-bar-held-*.png`, wide and narrow, in the dark and the light.
 */
import { expect, type Locator, type Page, test } from "@playwright/test"
import { join } from "node:path"
import { firstThread, pictures, read, startWindow, type Window } from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

const middleOf = async (one: Locator) => {
  const box = (await one.boundingBox())!
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

/** Takes `thing` by the pointer to `to`, and holds it there. */
async function carry(page: Page, thing: Locator, to: Locator) {
  const from = await middleOf(thing)
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(from.x + 3, from.y + 6, { steps: 3 })
  // The tray is there once the widget is lifted.
  await expect(to).toBeVisible()
  const at = await middleOf(to)
  await page.mouse.move(at.x, at.y, { steps: 8 })
}

test("a right-click on the Bar starts Edit bar, a widget goes to the tray and back, one dragged starts it by itself, and Esc ends it (#3920)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await firstThread(page)
  window.banda("act", "window.next")
  const bar = page.getByRole("banner")
  const clock = bar.locator("[data-widget='clock.now']")
  const problems = bar.locator("[data-widget='window.problems']")
  const tray = bar.getByRole("group", { name: "Edit bar" })
  const off = bar.locator("[data-zone='off']")
  const left = bar.locator("[data-zone='left']")
  const lists = () => read(join(dir, "config/look.toml")) ?? ""
  await expect(clock).toBeVisible()
  await expect(tray).toHaveCount(0)

  // A press that does not move is the widget's click, as before.
  await clock.getByRole("button").click()
  await expect(page.getByRole("grid")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(page.getByRole("grid")).toHaveCount(0)

  const composer = page.getByRole("textbox", { name: /Message/ }).first()
  await composer.click()
  await clock.click({ button: "right" })
  await expect(tray).toBeVisible()
  // One with nothing to say now stands as its icon, and says when it shows.
  await expect(problems).toBeVisible()
  await problems.hover()
  await expect(
    problems.getByText("shows only while there is one")
  ).toBeVisible()
  await clock.hover()
  await expect(clock.getByText("Clock", { exact: true })).toBeVisible()
  await pictures(window, "next-bar-edit")

  // Into the tray: no list names it.
  await carry(page, clock, off)
  await expect(bar.locator("[data-cell]")).toBeVisible()
  await page.mouse.up()
  await expect(off.locator("[data-widget='clock.now']")).toBeVisible()
  await expect.poll(lists).toMatch(/right = \[/)
  expect(lists()).not.toContain("clock.now")

  // What tells of Banda itself is not taken.
  await carry(page, problems, off)
  await page.mouse.up()
  await expect(off.locator("[data-widget='window.problems']")).toHaveCount(0)
  await expect(problems).toHaveCount(1)
  // The picture that flew is gone once it landed.
  await expect(page.locator("[data-carried]")).toHaveCount(0)

  await page.keyboard.press("Escape")
  await expect(tray).toHaveCount(0)
  await expect(clock).toHaveCount(0)
  // The keys are back where they were.
  await expect(composer).toBeFocused()

  // Dragged with no key, a widget starts Edit bar and the drag goes on;
  // Esc while it is held puts it back.
  const bell = bar.locator("[data-widget='notifications.recent']")
  await carry(page, bell, left)
  await expect(tray).toBeVisible()
  await expect(left.locator("[data-cell]")).toBeVisible()
  await page.screenshot({ path: "test-results/next-bar-held-1440.png" })
  await page.keyboard.press("Escape")
  await page.mouse.up()
  await expect(
    bar.locator("[data-zone='right'] [data-widget='notifications.recent']")
  ).toBeVisible()

  // Let go away from the Bar, it goes back.
  const start = await middleOf(bell)
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
  await page.mouse.move(start.x - 200, 600, { steps: 5 })
  await page.mouse.up()
  await expect(
    bar.locator("[data-zone='right'] [data-widget='notifications.recent']")
  ).toBeVisible()

  // Out of the tray, to the left.
  await carry(page, clock, left)
  await page.mouse.up()
  await expect(left.locator("[data-widget='clock.now']")).toBeVisible()
  await expect.poll(lists).toMatch(/left = \[.*"clock\.now".*\]/)
  await tray.getByRole("button", { name: "Done" }).click()
  await expect(tray).toHaveCount(0)
  await clock.getByRole("button").click()
  await expect(page.getByRole("grid")).toBeVisible()
})
