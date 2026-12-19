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
  window = await startWindow({ old: true })
  const { page } = window
  const { thread, composer } = await firstThread(page)
  await page.evaluate(() => {
    const heights: number[][] = []
    Object.assign(globalThis, { heights })
    const read = () => {
      const blocks = document.querySelectorAll("[data-quotable] [data-diagram]")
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
  const moves = () =>
    page.evaluate(() =>
      (globalThis as unknown as { heights: number[][] }).heights.map(
        (its) => its.length - 1
      )
    )
  await expect.poll(moves).toEqual([0, 1])
  // Nor after it is drawn.
  await page.waitForTimeout(500)
  expect(await moves()).toEqual([0, 1])
})
