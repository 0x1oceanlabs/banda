import { expect, test } from "@playwright/test"
import { firstThread, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

// A reply that moves under the pointer takes a press on a button for one on
// what came there: the window's first diagram, whose renderer is yet to
// load, moved it three times.
test("the window's first diagram keeps its place until it is drawn: a low one moves nothing, a tall one moves the reply once (#3832)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await firstThread(page)
  await page.evaluate(() => {
    const heights: number[][] = []
    Object.assign(globalThis, { heights })
    const read = () => {
      const blocks = document.querySelectorAll(
        "[data-quotable] [data-streamdown=mermaid-block]"
      )
      blocks.forEach((block, at) => {
        const its = (heights[at] ??= [])
        const now = Math.round(block.getBoundingClientRect().height)
        if (now !== its.at(-1)) its.push(now)
      })
      requestAnimationFrame(read)
    }
    read()
  })
  await composer.fill(
    [
      "Low:",
      "```mermaid\nflowchart LR\n  A --> B\n```",
      "Tall:",
      "```mermaid\nflowchart TD\n  A --> B --> C\n```",
      "That is all.",
    ].join("\n\n")
  )
  await composer.press("Enter")
  const drawn = thread
    .locator("[data-quotable]")
    .last()
    .locator("[data-streamdown=mermaid] svg .node")
  await expect(drawn).toHaveCount(5)
  // A frame more: the last height is the one it stays at.
  await page.waitForTimeout(200)
  const heights = await page.evaluate(
    () => (globalThis as unknown as { heights: number[][] }).heights
  )
  expect(heights[0]).toHaveLength(1)
  expect(heights[1]).toHaveLength(2)
})
