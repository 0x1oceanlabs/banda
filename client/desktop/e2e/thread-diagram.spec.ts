import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  atDoor,
  cardTab,
  cardTask,
  read,
  startWindow,
  type Window,
} from "./window"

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
  const { card, composer } = await cardTask(window)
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
  const drawn = card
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

// A label of more lines is HTML in Mermaid's SVG, and HTML's `<br>` has no
// end: as a picture, which is read as XML, the diagram was not drawn (#5619).
const broken = [
  "Two ways to break a line:",
  '```mermaid\nflowchart TD\n  A["one<br/>two"] --> B["a & b"]\n```',
  '```mermaid\nflowchart TD\n  A["one\\ntwo"]\n```',
  "That is all.",
].join("\n\n")

/** A reply with those diagrams, drawn in place. */
async function replied(window: Window) {
  const { card, composer } = await cardTask(window)
  await composer.fill(broken)
  await composer.press("Enter")
  const reply = card.locator("[data-quotable]").last()
  await expect(
    reply.locator("[data-streamdown=mermaid] svg .node")
  ).toHaveCount(3)
  const looks = reply.getByRole("button", { name: "Quick Look", exact: true })
  return { card, reply, looks, peek: window.page.locator("[data-peek]") }
}

test("a diagram with a line break in a label is drawn in Quick Look and as a Pane", async () => {
  window = await startWindow()
  const { page } = window
  const { card, reply, looks, peek } = await replied(window)
  // A picture the browser could not read has no width.
  const drawn = (within: Locator) =>
    expect
      .poll(() =>
        within
          .getByRole("img", { name: "diagram.svg" })
          .evaluate((img: HTMLImageElement) => img.naturalWidth)
      )
      .toBeGreaterThan(0)

  for (const at of [0, 1]) {
    await looks.nth(at).press("Enter")
    await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
    await drawn(peek)
    await page.keyboard.press("Escape")
    await expect(peek).toBeHidden()
  }

  const keep = reply.getByRole("button", { name: "Open as Pane" })
  await keep.first().press("Enter")
  await expect(cardTab(page, "Diagram")).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await drawn(card)
  await page.screenshot({ path: "test-results/thread-diagram-break.png" })
})

test("a diagram with a line break in a label saves as XML", async () => {
  test.skip(atDoor(), "the save dialog is the desktop's; a tab downloads")
  window = await startWindow()
  const { page, dir, app } = window
  const { looks, peek } = await replied(window)
  for (const at of [0, 1]) {
    const file = join(dir, `diagram-${at}.svg`)
    await app.evaluate(({ dialog }, filePath) => {
      dialog.showSaveDialog = (async () => ({
        canceled: false,
        filePath,
      })) as typeof dialog.showSaveDialog
    }, file)
    await looks.nth(at).press("Enter")
    await peek.getByRole("button", { name: "Save", exact: true }).click()
    const saved = () => read(file) ?? ""
    await expect.poll(saved).toMatch(/<\/svg>$/)
    const parsed = await page.evaluate((text) => {
      const xml = new DOMParser().parseFromString(text, "image/svg+xml")
      return {
        error: xml.querySelector("parsererror")?.textContent,
        breaks: xml.querySelectorAll("br").length,
      }
    }, saved())
    expect(parsed).toEqual({ error: undefined, breaks: 1 })
    await page.keyboard.press("Escape")
    await expect(peek).toBeHidden()
  }
})
