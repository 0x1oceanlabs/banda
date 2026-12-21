import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { cardTab, draftTask, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** A PNG of one pixel. */
const DOT =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg=="

test("Quick Look steps through a reply's picture, table and diagram on ← →, keeps one as a tab on ↵, and Space opens and closes it on a block (#3654)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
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

  // From the picture, → steps to the table, then the diagram, and stops
  // at the last; ← steps back.
  await looks.nth(0).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: dot.png")
  // From a chat, over the whole window at once: the sidebar and the Bar
  // too, with where it stands among the reply's blocks (#3671).
  await expect(peek).toHaveAttribute("data-whole", "")
  const box = (await peek.boundingBox())!
  const sidebar = (await page
    .getByRole("complementary", { name: "Sidebar" })
    .boundingBox())!
  expect(box.x).toBeLessThan(sidebar.x + sidebar.width / 2)
  expect(box.y).toBeLessThan(sidebar.y)
  await expect(peek.getByText("1 / 3")).toBeVisible()
  await expect(peek.getByRole("button", { name: "Previous" })).toBeDisabled()
  await expect(peek.getByRole("button", { name: "Fill the desk" })).toHaveCount(
    0
  )
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")
  await expect(peek.getByRole("table")).toBeVisible()
  await expect(peek.getByText("2 / 3")).toBeVisible()
  // The table is a sheet of its own size on the backdrop, not a card as
  // wide as the window; each act is there once.
  const sheet = (await peek.locator("[data-own-size]").boundingBox())!
  expect(sheet.width).toBeLessThan(box.width * 0.7)
  expect(sheet.height).toBeLessThan(box.height / 2)
  for (const name of ["Previous", "Next", "Open as Pane", "Close Table"])
    await expect(peek.getByRole("button", { name, exact: true })).toHaveCount(1)
  await expect(peek.getByRole("button", { name: "Source" })).toHaveCount(0)
  await expect(looks.nth(1)).toBeFocused()
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await expect(looks.nth(2)).toBeFocused()
  await expect(peek.locator('img[src^="data:image/svg+xml"]')).toBeVisible()
  await page.screenshot({ path: "test-results/thread-look-steps.png" })
  // At the last, › takes its press and does nothing: no press through it
  // on the backdrop closes Quick Look.
  const next = peek.getByRole("button", { name: "Next" })
  await expect(next).toBeDisabled()
  const at = (await next.boundingBox())!
  await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2)
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await expect(looks.nth(2)).toBeFocused()
  // Its ‹ at the side steps as ← does.
  await peek.getByRole("button", { name: "Previous" }).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")
  await looks.nth(1).focus()

  // Space on the block it shows closes it, and Space again opens it.
  await expect(looks.nth(1)).toBeFocused()
  await page.keyboard.press("Space")
  await expect(peek).toBeHidden()
  await page.keyboard.press("Space")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")

  // The composer keeps its own keys while Quick Look shows.
  // Under Quick Look, so by the focus as Tab gives it.
  await composer.focus()
  await page.keyboard.type("a b")
  await page.keyboard.press("ArrowLeft")
  await page.keyboard.press("Space")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")
  await expect(composer).toHaveText("a  b")

  // A press on the backdrop beside the block closes it, and the keys stay
  // on the block: Space opens it again.
  await looks.nth(1).focus()
  await page.mouse.click(box.x + box.width / 2, box.y + box.height - 20)
  await expect(peek).toBeHidden()
  await expect(looks.nth(1)).toBeFocused()
  await page.keyboard.press("Space")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")

  // With no more to fill, the menu's key closes it and opens the menu.
  await page.keyboard.press("Alt+Space")
  await expect(peek).toBeHidden()
  await expect(page.getByRole("dialog", { name: "Banda menu" })).toBeVisible()
  await page.keyboard.press("Escape")
  await looks.nth(1).focus()
  await page.keyboard.press("Space")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")

  // ↵ keeps what it shows as a tab beside the Task.
  await looks.nth(1).focus()
  await page.keyboard.press("Enter")
  await expect(peek).toBeHidden()
  await expect(cardTab(page, "Table")).toHaveAttribute("aria-selected", "true")
})

test("Quick Look steps through draft pictures apart from the Thread until the message is sent (#4937)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("Compare:\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\nEnd.")
  await composer.press("Enter")
  const table = thread.getByRole("button", { name: "Quick Look", exact: true })
  await expect(table).toBeVisible()

  const dot = join(dir, "dot.png")
  writeFileSync(dot, Buffer.from(DOT, "base64"))
  await thread
    .locator('input[type="file"]')
    .setInputFiles([join(import.meta.dirname, "shot.png"), dot])
  const draft = thread.getByRole("list", { name: "Images to send" })
  const first = draft.getByRole("button", { name: "Quick Look shot.png" })
  const second = draft.getByRole("button", { name: "Quick Look dot.png" })
  await expect(second).toBeVisible()
  await composer.fill("My draft")
  const peek = page.locator("[data-peek]")

  // Neither direction crosses between the reply and the draft.
  await table.click()
  await expect(peek.getByText("1 / 1")).toBeVisible()
  await expect(peek.getByRole("button", { name: "Next" })).toBeDisabled()
  await page.keyboard.press("ArrowRight")
  await expect(table).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(peek).toBeHidden()
  await first.click()
  await expect(peek.getByText("1 / 2")).toBeVisible()
  await expect(peek.getByRole("button", { name: "Previous" })).toBeDisabled()
  await page.keyboard.press("ArrowLeft")
  await expect(first).toBeFocused()
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: dot.png")
  await expect(peek.getByText("2 / 2")).toBeVisible()
  await expect(second).toBeFocused()
  await peek.getByRole("button", { name: "Previous" }).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: shot.png")
  await expect(first).toBeFocused()
  await page.keyboard.press("Space")
  await expect(peek).toBeHidden()
  await page.keyboard.press("Space")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: shot.png")
  await page.keyboard.press("Enter")
  await expect(cardTab(page, "shot.png")).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await expect(composer).toHaveText("My draft")
  await expect(second).toBeVisible()

  // Once sent the very same pictures follow the reply.
  await composer.press("Enter")
  await expect(draft).toBeHidden()
  await expect(
    thread.getByRole("button", { name: "Quick Look dot.png" })
  ).toBeVisible()
  await table.click()
  await expect(peek.getByText("1 / 3")).toBeVisible()
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: shot.png")
})

test("in the new window, a block kept from Quick Look, by its button or ↵, is a tab beside its Agent (#2742)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill(
    [
      "Two blocks:",
      "| A | B |\n|---|---|\n| 1 | 2 |",
      "```mermaid\ngraph TD; A-->B\n```",
      "That is all.",
    ].join("\n\n")
  )
  await composer.press("Enter")
  await expect(
    thread.getByRole("img", { name: "Mermaid chart" }).last()
  ).toBeVisible()
  const card = page.locator("[data-next-card]")
  const looks = card
    .locator("[data-quotable]")
    .last()
    .getByRole("button", { name: "Quick Look", exact: true })
  const peek = page.locator("[data-peek]")
  const tab = (name: string) => card.getByRole("tab", { name, exact: true })

  await looks.nth(0).focus()
  await page.keyboard.press("Space")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")
  await page.keyboard.press("Enter")
  await expect(peek).toBeHidden()
  await expect(tab("Table")).toHaveAttribute("aria-selected", "true")
  // The Agent stays at the left: its reply and its composer.
  await expect(looks.nth(1)).toBeVisible()

  // Stepped to in Quick Look, the next one joins the same Task. By the
  // mouse: the focus come to the Agent's tile by a key is its composer's.
  await looks.nth(0).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")
  await page.keyboard.press("ArrowRight")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await peek.getByRole("button", { name: "Open as Pane" }).click()
  await expect(peek).toBeHidden()
  await expect(tab("Diagram")).toHaveAttribute("aria-selected", "true")
  await expect(looks.nth(1)).toBeVisible()
  await page.screenshot({ path: "test-results/thread-look-kept-next.png" })

  // Kept already, it comes to the front and is no second tab.
  await looks.nth(0).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")
  await page.keyboard.press("Enter")
  await expect(tab("Table")).toHaveAttribute("aria-selected", "true")
  await expect(tab("Table")).toHaveCount(1)
})
