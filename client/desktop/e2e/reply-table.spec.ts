import { expect, type Locator, test } from "@playwright/test"
import { draftTask, startWindow, type Window } from "./window"

/**
 * A table in a reply (ADR 0193, decisions 2 and 5; #5915), with the real
 * layout: its words wrap to the talk's width, one of many columns scrolls
 * sideways with its edges faded, and a longer one shows ten rows.
 */
let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

const table = (rows: string[][]) =>
  [rows[0]!, rows[0]!.map(() => "---"), ...rows.slice(1)]
    .map((row) => `| ${row.join(" | ")} |`)
    .join("\n")

const LONG =
  "593 tests, the build, TypeScript and the linter passed, and there are no warnings at all"
const TWO = table([
  ["Task", "State"],
  ["Setting up the agents, a worktree each, review and CI", "PR is open"],
  ["Local checks of the branch #65", LONG],
])
const EIGHT = table([
  "Server,Region,Cores,Memory GB,Disk GB,Traffic TB,Price $,Good for".split(
    ","
  ),
  ["CX42", "Helsinki", "8", "16", "160", "20", "17.90", "Yes, for a year"],
  ["CCX33", "Falkenstein", "8", "32", "240", "30", "56.90", "No, costs a lot"],
])
const MANY = table([
  ["Page", "Found", "ms"],
  ...Array.from({ length: 14 }, (_, at) => [
    `Page ${at + 1}`,
    at === 13 ? "The pelican stands under the head" : "All is well",
    `${120 + at * 37}`,
  ]),
])

/** How far `box` can scroll each way. */
const beyond = (box: Locator) =>
  box.evaluate((one) => [
    one.scrollWidth - one.clientWidth,
    one.scrollHeight - one.clientHeight,
  ])

/** How far the words of `box` fade before and after, in px. */
const edges = (box: Locator) =>
  box.evaluate((one) => {
    const style = getComputedStyle(one)
    return ["--scroll-fade-s", "--scroll-fade-e"].map((name) =>
      parseFloat(style.getPropertyValue(name))
    )
  })

test("a reply's table wraps to the talk, scrolls only sideways and only with many columns, and shows ten rows until asked (#5915)", async () => {
  window = await startWindow()
  const { page } = window
  await page.setViewportSize({ width: 1440, height: 1000 })
  const { thread, composer } = await draftTask(window)
  await composer.fill(["Three:", TWO, EIGHT, MANY, "End."].join("\n\n"))
  await composer.press("Enter")
  const reply = thread.locator("[data-quotable]").last()
  const boxes = reply.locator("[data-table-box]")
  await expect(boxes).toHaveCount(3)
  const [two, eight, many] = [boxes.nth(0), boxes.nth(1), boxes.nth(2)]
  await expect(many.getByRole("row")).not.toHaveCount(0)

  // Two columns fit, with a long cell on lines of its own.
  expect(await beyond(two)).toEqual([0, 0])
  expect(await edges(two)).toEqual([0, 0])
  const long = two.getByRole("cell", { name: LONG })
  expect((await long.boundingBox())!.height).toBeGreaterThan(50)

  // The name its buttons cover fades whole as the pointer comes.
  const seen = (box: Locator, name: string) =>
    box
      .getByRole("columnheader", { name })
      .evaluate((cell) => getComputedStyle(cell).webkitTextFillColor)
  const none = "rgba(0, 0, 0, 0)"
  expect(await seen(many, "ms")).not.toBe(none)
  await many.hover()
  await expect.poll(() => seen(many, "ms")).toBe(none)
  expect(await seen(many, "Found")).not.toBe(none)

  // Eight do not in a narrow window: they scroll whole, the first column too.
  await page.setViewportSize({ width: 600, height: 1000 })
  await page.mouse.move(0, 0)
  const [sideways, down] = await beyond(eight)
  expect(sideways).toBeGreaterThan(0)
  expect(down).toBe(0)
  await expect.poll(() => edges(eight)).toEqual([0, 24])
  const first = eight.getByRole("cell", { name: "CX42" })
  const at = (await first.boundingBox())!.x
  await eight.evaluate((box) => (box.scrollLeft = box.scrollWidth))
  await expect.poll(() => edges(eight)).toEqual([24, 0])
  expect((await first.boundingBox())!.x).toBeLessThan(at)
  // What stands under the buttons fades while they show.
  const acts = reply.locator("[data-table-acts]").nth(1)
  await expect(acts).toHaveCSS("opacity", "0")
  await eight.hover()
  await expect(acts).toHaveCSS("opacity", "1")
  await expect.poll(() => seen(eight, "Good for")).toBe(none)
  expect(await seen(eight, "Cores")).not.toBe(none)
  await expect.poll(() => edges(eight)).toEqual([24, 0])
  // A short value stays on one line, and a number stands at the right.
  const price = eight.getByRole("cell", { name: "17.90" })
  await expect(price).toHaveCSS("text-align", "right")
  await expect(price).toHaveCSS("white-space", "nowrap")

  // Ten rows, then all: no column moves.
  const head = many.getByRole("columnheader")
  const places = () =>
    head.evaluateAll((all) =>
      all.map((one) => Math.round(one.getBoundingClientRect().left))
    )
  const tenth = many.locator("tbody > tr").nth(9)
  const last = many.locator("tbody > tr").nth(13)
  await expect(tenth).toBeVisible()
  await expect(last).toBeHidden()
  const before = await places()
  await reply.getByRole("button", { name: "Show all 14 rows" }).click()
  await expect(last).toBeVisible()
  // The press keeps the focus, and the table's own buttons still go.
  await page.mouse.move(0, 0)
  await expect(reply.locator("[data-table-acts]").nth(2)).toHaveCSS(
    "opacity",
    "0"
  )
  expect(await places()).toEqual(before)
  expect(await beyond(many)).toEqual([0, 0])
  // Folded back, its button stays in sight.
  await page.setViewportSize({ width: 600, height: 480 })
  await reply.getByRole("button", { name: "Show less" }).click()
  await expect(last).toBeHidden()
  await expect(
    reply.getByRole("button", { name: "Show all 14 rows" })
  ).toBeInViewport()

  // Find opens the table while its word is there.
  await composer.press("ControlOrMeta+f")
  const find = thread.getByRole("textbox", { name: "Find in thread" })
  await find.fill("pelican")
  await find.press("Shift+Enter")
  await expect(last).toBeInViewport()
  await find.press("Escape")
  await expect(last).toBeHidden()

  // Quick Look shows the long cell whole.
  await reply
    .getByRole("button", { name: "Quick Look", exact: true })
    .first()
    .click()
  const whole = page.locator("[data-peek]").getByRole("cell", { name: LONG })
  await expect(whole).toBeVisible()
  expect(
    await whole.evaluate(
      (cell) => cell.scrollWidth <= cell.clientWidth && cell.clientHeight > 30
    )
  ).toBe(true)

  // As a Pane, narrower, its columns give way and none of it is cut.
  await page.keyboard.press("Escape")
  await page.setViewportSize({ width: 1440, height: 1000 })
  await reply.getByRole("button", { name: "Open as Pane" }).first().click()
  const pane = page.getByRole("table", { name: "table.csv" })
  await expect(pane.getByRole("cell", { name: LONG })).toBeVisible()
  await expect.poll(() => beyond(pane)).toEqual([0, 0])
})
