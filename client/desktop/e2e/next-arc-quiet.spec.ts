/**
 * An Arc's quiet chat (#5644): turns it came by itself in and left its
 * Person nothing are one line in the middle, which opens to each; what
 * another Task wrote is folded under its line, which Find opens. Its
 * pictures are `next-arc-quiet-*.png`.
 */
import { expect, test } from "@playwright/test"
import {
  addWork,
  call,
  leaveSidebar,
  pictures,
  send,
  sidebarOf,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

test("an Arc's empty wakes are one line that opens to each, another Task's letter is folded under its line, and Find opens both (#5644)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "banda arc")
  await send(window, "compare providers")
  const arc = threadNamed(window, "banda arc")!.id
  call(window, "agents.make_arc", { task: arc, arc: true })
  const says = (thread: string, method: string, ask: object) =>
    call(window!, "agents.send", {
      thread,
      text: `banda call ${method} ${JSON.stringify(ask)}`,
    })
  const sidebar = sidebarOf(page)
  await expect(sidebar.locator("[data-arc]")).toBeVisible()
  await sidebar.locator("[data-arc]").click()
  await leaveSidebar(page)

  // Its time comes twice, and it has nothing for its Person.
  says(arc, "agents.wait", { after: "0.1m", to: "say nothing" })
  says(arc, "agents.wait", { after: "0.2m", to: "look first and say nothing" })
  const card = page.locator("[data-next-card]")
  const row = card.getByRole("button", { name: /looked in/ })
  await expect(row).toHaveAccessibleName(
    /^\d.* · looked in 2 times, nothing for you$/,
    { timeout: 40_000 }
  )
  await expect(card.getByText(/^Came by itself/)).toHaveCount(0)
  await expect(card.getByText("SILENT")).toHaveCount(0)
  const middle = async () => {
    const [its, chat] = await Promise.all([
      row.boundingBox(),
      card.locator("[data-chat]:visible").first().boundingBox(),
    ])
    return Math.abs(its!.x + its!.width / 2 - (chat!.x + chat!.width / 2))
  }
  expect(await middle()).toBeLessThan(12)

  // It opens by keys to when each was and why, and one to what it did.
  await row.focus()
  await page.keyboard.press("Enter")
  await expect(row).toHaveAttribute("aria-expanded", "true")
  const why = card.getByText(/· The time this Agent waited for has come\.$/)
  await expect(why).toHaveCount(2)
  await expect(card.getByText("I look.")).toHaveCount(0)
  await card
    .getByRole("button", { name: /The time this Agent waited for has come/ })
    .click()
  await expect(card.getByText("I look.")).toBeVisible()
  await pictures(window, "next-arc-quiet-open")
  await row.click()
  await expect(why).toHaveCount(0)

  // Another Task writes: its line says who, and the letter opens under it.
  const other = threadNamed(window, "compare providers")!.id
  says(other, "agents.tell", {
    task: arc,
    text: "Helsinki is the cheapest, twenty a month.",
  })
  const letter = card.getByRole("button", {
    name: /^Came by itself · \d.* · compare providers wrote$/,
  })
  await expect(letter).toBeVisible({ timeout: 30_000 })
  const text = card.locator("[data-quotable]", {
    hasText: /^Helsinki is the cheapest/,
  })
  await expect(text).toHaveCount(0)
  await letter.focus()
  await page.keyboard.press("Enter")
  await expect(text).toBeVisible()
  await expect(card.getByRole("button", { name: /Told by/ })).toBeVisible()
  await pictures(window, "next-arc-quiet-letter")
  await letter.click()
  await expect(text).toHaveCount(0)

  // Find opens what holds its words, and gives it back shut.
  await card
    .getByRole("textbox", { name: "Message to Fake AI" })
    .press("ControlOrMeta+f")
  const find = card.getByRole("textbox", { name: "Find in thread" })
  await find.fill("twenty a month")
  await expect(text).toBeVisible()
  await find.fill("I look.")
  await expect(card.getByText("I look.")).toBeVisible()
  await expect(text).toHaveCount(0)
  await find.press("Escape")
  await expect(card.getByText("I look.")).toHaveCount(0)

  // Shut, no line is wider than its place, as narrow as a phone.
  await pictures(window, "next-arc-quiet", [1440, 728, 390])
  for (const line of [row, letter])
    expect(
      await line.evaluate((one) => one.scrollWidth - one.clientWidth)
    ).toBeLessThanOrEqual(0)

  // A letter it has no word on is in the wake it opened, open at once, and
  // no wider than the chat however long it is.
  says(other, "agents.tell", {
    task: arc,
    text: "say nothing of it: Helsinki has twenty seats more, by the lake, beside the station, and each costs what it did before.",
  })
  const last = card.getByRole("button", { name: /looked in, nothing/ })
  await expect(last).toBeVisible({ timeout: 30_000 })
  await last.click()
  await card
    .getByRole("button", { name: /^\d.* · compare providers wrote$/ })
    .click()
  const seats = card.locator("[data-quotable]", { hasText: /twenty seats/ })
  await expect(seats).toBeVisible()
  const [its, chat] = await Promise.all([
    seats.boundingBox(),
    card.locator("[data-chat]:visible").first().boundingBox(),
  ])
  expect(its!.x).toBeGreaterThanOrEqual(chat!.x)
  expect(its!.x + its!.width).toBeLessThanOrEqual(chat!.x + chat!.width)
  await pictures(window, "next-arc-quiet-wake-letter", [728, 390])
})
