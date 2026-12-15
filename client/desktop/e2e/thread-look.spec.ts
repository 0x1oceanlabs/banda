import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { firstThread, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** A PNG of one pixel. */
const DOT =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg=="

test("Quick Look steps through a reply's picture, table and diagram on ← →, keeps one as a Pane on ↵, and Space opens and closes it on a block (#3654)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await firstThread(page)
  const project = join(dir, "root", "Work")
  mkdirSync(project, { recursive: true })
  writeFileSync(join(project, "dot.png"), Buffer.from(DOT, "base64"))
  await composer.fill(
    [
      "Three blocks:",
      `![a dot](${join(project, "dot.png")})`,
      "| A | B |\n|---|---|\n| 1 | 2 |",
      "```mermaid\ngraph TD; A-->B\n```",
      // A line after it, so the composer's fence closes before the end.
      "That is all.",
    ].join("\n\n")
  )
  await composer.press("Enter")
  const reply = thread.locator("[data-quotable]").last()
  await expect(reply.getByRole("img", { name: "Mermaid chart" })).toBeVisible()
  const looks = reply.getByRole("button", { name: "Quick Look", exact: true })
  await expect(looks).toHaveCount(3)
  const peek = page.locator("[data-peek]")
  const title = async () =>
    (await peek.getAttribute("aria-label"))!.replace("Quick Look: ", "")

  // From the picture, → steps to the table, then the diagram, and stops
  // at the last; ← steps back.
  await looks.nth(0).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: dot.png")
  await page.keyboard.press("ArrowRight")
  await expect(peek.locator("table")).toBeVisible()
  const table = await title()
  await expect(looks.nth(1)).toBeFocused()
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await expect(looks.nth(2)).toBeFocused()
  await page.screenshot({ path: "test-results/thread-look-steps.png" })
  await page.keyboard.press("ArrowLeft")
  await expect(peek).toHaveAttribute("aria-label", `Quick Look: ${table}`)

  // ↵ keeps what it shows as a Pane beside the Thread.
  await page.keyboard.press("Enter")
  await expect(peek).toBeHidden()
  await expect(
    page
      .locator("section[data-tile]")
      .filter({ has: page.getByRole("heading", { name: table }) })
  ).toHaveCount(1)

  // Space on a block's Quick Look opens it, and Space again closes it.
  await looks.nth(2).focus()
  await page.keyboard.press("Space")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await page.keyboard.press("Space")
  await expect(peek).toBeHidden()

  // The composer keeps its own keys while Quick Look shows.
  await looks.nth(0).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: dot.png")
  await composer.click()
  await page.keyboard.type("a b")
  await page.keyboard.press("ArrowLeft")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: dot.png")
  await expect(composer).toHaveText("a b")
})
