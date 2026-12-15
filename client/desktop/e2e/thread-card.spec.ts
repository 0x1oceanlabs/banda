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
  const expand = card.getByRole("button", { name: "Show full message" })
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
