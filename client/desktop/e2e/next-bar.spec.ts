/**
 * The new window's Bar is arranged in place (#3920, #3926; #2742, rows 32 to
 * 34, 49 and 58): Edit bar by a right-click or by a widget dragged with no
 * key, its tray, a widget's card, and what they write. Its pictures are
 * `next-bar-edit-*.png`, `next-bar-tray-*.png`, `next-bar-held-*.png` and
 * `next-bar-card-*.png`, wide and narrow, in the dark and the light.
 */
import { expect, type Locator, type Page, test } from "@playwright/test"
import { writeFileSync } from "node:fs"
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

  // What tells of Banda itself goes there too, and says there when it
  // shows (#3920, Roma's word of 2026-12-17).
  const own = ["window.problems", "window.update", "window.connection"]
  for (const id of own) {
    await carry(page, bar.locator(`[data-widget='${id}']`), off)
    await page.mouse.up()
    await expect(off.locator(`[data-widget='${id}']`)).toBeVisible()
  }
  await expect.poll(lists).not.toContain("window.connection")
  expect(lists()).not.toContain("window.update")
  // The picture that flew is gone once it landed.
  await expect(page.locator("[data-carried]")).toHaveCount(0)
  const connection = off.locator("[data-widget='window.connection']")
  await connection.hover()
  await expect(
    connection.getByText("shows only while the engine does not answer")
  ).toBeVisible()
  await pictures(window, "next-bar-tray")
  // The tray gives it back.
  const right = bar.locator("[data-zone='right']")
  await carry(page, problems, right)
  await page.mouse.up()
  await expect(right.locator("[data-widget='window.problems']")).toBeVisible()
  await expect.poll(lists).toMatch(/right = \[.*"window\.problems".*\]/)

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

test("a click on a widget in Edit bar opens its card: its own settings, written to their file, and where it goes (#3926)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await firstThread(page)
  window.banda("act", "window.next")
  const bar = page.getByRole("banner")
  const tray = bar.getByRole("group", { name: "Edit bar" })
  const agents = bar.locator("[data-widget='sidebar.counts']")
  const problems = bar.locator("[data-widget='window.problems']")
  const clock = bar.locator("[data-widget='clock.now']")
  const card = (name: string) => page.getByRole("dialog", { name, exact: true })
  const sidebar = () => read(join(dir, "config/sidebar.toml")) ?? ""
  const lists = () => read(join(dir, "config/look.toml")) ?? ""

  // One with settings says so by its ▾, one without has none.
  await clock.click({ button: "right" })
  await expect(tray).toBeVisible()
  const more = agents.getByRole("button", { name: "Agents settings" })
  await expect(more).toBeVisible()
  await expect(clock.getByRole("button", { name: /settings$/ })).toHaveCount(0)

  await more.click()
  const mine = card("Agents")
  await expect(mine).toBeVisible()
  await expect(mine).toHaveCSS("opacity", "1")
  await pictures(window, "next-bar-card")
  const shows = mine.getByRole("radiogroup", { name: "Shows" })
  await shows.getByRole("radio", { name: "Always" }).click()
  await expect.poll(sidebar).toMatch(/show = "always"/)
  await expect(shows.getByRole("radio", { name: "Always" })).toBeChecked()
  await mine.getByRole("switch", { name: "Words" }).click()
  await expect.poll(sidebar).toMatch(/words = /)

  // A click on the same widget closes it, and one on another takes it there.
  await agents.click()
  await expect(mine).toHaveCount(0)
  await agents.click()
  await expect(mine).toBeVisible()
  await problems.click()
  await expect(mine).toHaveCount(0)
  // What tells of Banda itself has nothing to set, and goes off the Bar
  // as any (#3920).
  const theirs = card("Problems")
  await expect(theirs).toContainText(
    "Nothing to set: it shows only while there is one."
  )
  await expect(
    theirs.getByRole("button", { name: "Take off the bar" })
  ).toBeVisible()
  // Esc takes the card away, and then Edit bar.
  await page.keyboard.press("Escape")
  await expect(theirs).toHaveCount(0)
  await expect(tray).toBeVisible()

  // The keys reach a widget with no settings too, and Esc closes its card
  // from there.
  const whole = clock.getByRole("button", { name: "Clock", exact: true })
  await whole.focus()
  await page.keyboard.press("Enter")
  await expect(card("Clock")).toBeVisible()
  await whole.focus()
  await page.keyboard.press("Escape")
  await expect(card("Clock")).toHaveCount(0)
  await expect(tray).toBeVisible()

  // It goes where its card says, off the Bar and back.
  await clock.click()
  await card("Clock").getByRole("button", { name: "Move to Left" }).click()
  await expect(card("Clock")).toHaveCount(0)
  await expect(
    bar.locator("[data-zone='left'] [data-widget='clock.now']")
  ).toBeVisible()
  await expect.poll(lists).toMatch(/left = \[.*"clock\.now".*\]/)
  await clock.click()
  await card("Clock").getByRole("button", { name: "Take off the bar" }).click()
  await expect(
    bar.locator("[data-zone='off'] [data-widget='clock.now']")
  ).toBeVisible()
  await expect.poll(lists).not.toContain("clock.now")
  await clock.click()
  await card("Clock").getByRole("button", { name: "Move to Right" }).click()
  await expect(
    bar.locator("[data-zone='right'] [data-widget='clock.now']")
  ).toBeVisible()

  // A widget dragged is no click: no card comes.
  await carry(page, clock, bar.locator("[data-zone='center']"))
  await page.mouse.up()
  await expect(
    bar.locator("[data-zone='center'] [data-widget='clock.now']")
  ).toBeVisible()
  await expect(page.locator("[data-carried]")).toHaveCount(0)
  await expect(card("Clock")).toHaveCount(0)
  // Edit bar ends with the window it is in.
  window.banda("act", "window.next")
  await expect(tray).toHaveCount(0)
  window.banda("act", "window.next")
  await expect(clock).toBeVisible()
  await expect(tray).toHaveCount(0)
})

test("the cup keeps this machine awake by hand, for how long, and turns the two rules of its machine.toml, as Settings does (#3074)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await firstThread(page)
  window.banda("act", "window.next")
  const bar = page.getByRole("banner")
  const cup = bar.locator("[data-widget='machines.awake'] button")
  const card = page.getByRole("dialog", { name: /^Keep .* awake$/ })
  const file = () => read(join(dir, "config/machine.toml")) ?? ""
  await expect(cup).toBeVisible()
  await expect(cup).not.toHaveAttribute("data-held")

  await cup.click()
  await expect(card).toBeVisible()
  const keep = card.getByRole("switch", { name: /^Keep .* awake$/ })
  const long = card.getByRole("group", { name: "How long" })
  await expect(keep).toHaveAttribute("aria-checked", "false")

  // An hour: a time in machine.toml, and steam.
  await long.getByRole("button", { name: "1 hour" }).click()
  await expect.poll(file).toMatch(/^awake-until = "20\d\d-.*Z"$/m)
  await expect(keep).toHaveAttribute("aria-checked", "true")
  // It stands as the time it ends, as Settings says it.
  await expect(long.locator("[aria-pressed='true']")).toHaveText(
    /^Until (\w{3} )?\d+:\d\d$/
  )
  await expect(cup).toHaveAttribute("data-held", "true")
  await expect(card).toContainText("Awake now: you keep it until")

  // The switch off takes the line out; on again, until turned off.
  await keep.click()
  await expect.poll(file).not.toMatch(/^awake-until/m)
  await expect(cup).not.toHaveAttribute("data-held")
  await keep.click()
  await expect.poll(file).toMatch(/^awake-until = "turned-off"$/m)
  await expect(
    long.getByRole("button", { name: "Until I turn it off" })
  ).toHaveAttribute("aria-pressed", "true")
  await expect(card).toContainText(
    "Awake now: you keep it until you turn it off."
  )

  // The two rules are machine.toml's keys, as Settings writes them.
  const plugged = card.getByRole("switch", { name: "While plugged in" })
  await expect(plugged).toHaveAttribute("aria-checked", "false")
  await plugged.click()
  await expect.poll(file).toMatch(/^awake-plugged-in = true$/m)
  await expect(plugged).toHaveAttribute("aria-checked", "true")
  await pictures(window, "next-bar-awake")
  await plugged.click()
  await expect.poll(file).not.toMatch(/^awake-plugged-in/m)

  // Written by hand, the cup follows the file.
  await keep.click()
  await expect.poll(file).not.toMatch(/^awake-until/m)
  await page.keyboard.press("Escape")
  await expect(card).toHaveCount(0)
  writeFileSync(
    join(dir, "config/machine.toml"),
    `${file()}awake-until = "turned-off"\n`
  )
  await expect(cup).toHaveAttribute("data-held", "true")
})
