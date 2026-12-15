import { expect, test } from "@playwright/test"
import { agentSays, firstThread, startWindow, type Window } from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("the Task card keeps the last reply's actions in reach and each writer with their message", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  window.banda("act", "window.next")
  const card = page.locator("[data-next-card]")
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  const replies = card.locator("[data-slot=message][data-align=start]")
  const actions = replies.locator("[data-slot=message-meta] > div")
  // The scroller reserves room for a scrollbar on some platforms.
  // Its rows must still share both edges with the composer.
  const aligned = () =>
    card.evaluate((root) => {
      const [log, dock] = root.querySelectorAll("[data-chat]")
      const row = log
        .querySelector("[data-slot=message]")!
        .getBoundingClientRect()
      const frame = dock.getBoundingClientRect()
      const style = getComputedStyle(dock)
      return Math.max(
        Math.abs(row.left - frame.left - parseFloat(style.paddingLeft)),
        Math.abs(row.right - frame.right + parseFloat(style.paddingRight))
      )
    })
  await page.mouse.move(0, 0)
  await expect(actions).toHaveCSS("opacity", "1")
  await expect(actions.locator("time")).toHaveCSS("opacity", "0")

  await expect.poll(aligned).toBeLessThan(1)
  await box.fill("again")
  await box.press("Enter")
  await expect(replies.last()).toContainText("You said: again")
  await expect(actions).toHaveCount(2)
  await expect(actions.first()).toHaveCSS("opacity", "0")
  await expect(actions.last()).toHaveCSS("opacity", "1")
  const copy = actions.first().getByRole("button", { name: "Copy the message" })
  await copy.focus()
  await expect(actions.first()).toHaveCSS("opacity", "1")
  await expect(actions.first().locator("time")).toHaveCSS("opacity", "1")
  // The button hangs over the text edge. Its outer edge stays clickable.
  await copy.hover({ position: { x: 2, y: 12 } })
  await page.mouse.move(0, 0)
  await box.focus()
  await expect(actions.first()).toHaveCSS("opacity", "0")
  await replies.first().hover()
  await expect(actions.first()).toHaveCSS("opacity", "1")

  await agentSays(window, "send", { harness: "fake", text: "look around" })
  const other = card.locator("[data-slot=bubble-content]").filter({
    has: page.getByRole("button", { name: "Answered by look around" }),
  })
  await expect(other.locator("[data-quotable]")).toContainText("look around")
  await page.setViewportSize({ width: 360, height: 800 })
  await box.fill("toil 5 " + "long message ".repeat(50))
  await box.press("Enter")
  const work = card
    .getByRole("button", { name: /Worked for .*edited a file/ })
    .last()
  await expect(work).toBeVisible()
  const expand = card.getByRole("button", { name: "Show more" })
  await expand.click()
  await card.getByRole("button", { name: "Show less" }).click()
  await expect(expand).toBeVisible()
  const title = work.locator("[data-slot=trace-title]")
  await expect
    .poll(() => title.evaluate((el) => el.scrollWidth <= el.clientWidth))
    .toBe(true)
  await expect
    .poll(() =>
      card.getByRole("log").evaluate((el) => el.scrollWidth <= el.clientWidth)
    )
    .toBe(true)
  await expect.poll(aligned).toBeLessThan(1)
  await work.click()
  await expect(work).toHaveAttribute("aria-expanded", "true")
})

test("the Task card keeps the whole reply selectable and Quote in the Pane as it narrows", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill(
    "Quote these words. " + "Another line of prose. ".repeat(9)
  )
  await composer.press("Enter")
  await expect(page.locator("[data-quotable]")).toContainText(
    "Quote these words."
  )
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 815 })
  const card = page.locator("[data-next-card]")
  const reply = card.locator("[data-quotable]")
  const quote = card.getByRole("button", { name: "Quote", exact: true })
  await expect(reply).toBeVisible()
  // The row's paint containment used to round off the first letter.
  await expect
    .poll(() =>
      reply.evaluate((el) => {
        const { left, top } = el.getBoundingClientRect()
        return el.contains(document.elementFromPoint(left + 1, top + 1))
      })
    )
    .toBe(true)
  await reply
    .locator("p")
    .first()
    .evaluate((el) => document.getSelection()!.selectAllChildren(el))
  // Paint behind the transparent border too, even over another line.
  await expect(quote).toHaveCSS("background-clip", "border-box")
  await quote.hover()
  await expect(quote).toHaveCSS("background-clip", "border-box")
  await page.setViewportSize({ width: 390, height: 815 })
  await expect(quote).toBeInViewport({ ratio: 1 })
  await quote.click()
  await expect(card.locator("blockquote")).toContainText("Quote these words.")
})

test("Quote fits beside a finished line and clears a selection with text after it", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill(
    "A short **ending**.\n\n**The next paragraph stays readable beside the selection.**"
  )
  await composer.press("Enter")
  await expect(page.locator("[data-quotable]")).toContainText("A short ending.")
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 815 })
  const card = page.locator("[data-next-card]")
  const reply = card.locator("[data-quotable]")
  const quote = card.getByRole("button", { name: "Quote", exact: true })
  const first = reply.locator("p").first()
  await first.evaluate((el) => document.getSelection()!.selectAllChildren(el))
  await expect(quote).toBeVisible()
  const last = await first.evaluate(() => {
    const rects = document.getSelection()!.getRangeAt(0).getClientRects()
    const end = rects[rects.length - 1]!
    return { right: end.right, bottom: end.bottom }
  })
  const pill = (await quote.boundingBox())!
  expect(pill.x).toBeGreaterThan(last.right)
  expect(pill.y).toBeLessThan(last.bottom)
  const next = (await reply.locator("p").nth(1).boundingBox())!
  expect(pill.y + pill.height).toBeLessThan(next.y)

  // A partial selection has words to its right. Quote must go above it.
  await first.evaluate((el) => {
    const node = el.firstChild!
    document
      .getSelection()!
      .setBaseAndExtent(node, node.textContent!.length, node, 0)
  })
  const top = (await first.boundingBox())!.y
  await expect
    .poll(async () => {
      const button = (await quote.boundingBox())!
      return button.y + button.height
    })
    .toBeLessThan(top)
  const work = (await card
    .getByRole("button", { name: /^Worked for/ })
    .boundingBox())!
  expect((await quote.boundingBox())!.x).toBeGreaterThan(work.x + work.width)
  await quote.click()
  await expect(card.locator("blockquote")).toHaveText("You said: A short")
})
