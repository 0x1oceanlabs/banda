import { existsSync, mkdirSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { cardTask, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("Quick Look's Save puts a reply's table, as CSV, and its diagram, as SVG, where the Person picks, none in the Project (#3673)", async () => {
  window = await startWindow()
  const { page, dir, app } = window
  const { card, composer } = await cardTask(window)
  const project = join(dir, "root", "Work")
  await composer.fill(
    [
      // The comment draws no table. Save must get the second table's
      // values even when the first has the same columns (#4070).
      "Three blocks:",
      "<!-- <table> -->",
      "| A | B |\n|---|---|\n| 9 | 8 |",
      "And then:",
      "| A | B |\n|---|---|\n| 1 | 2 |",
      "```mermaid\ngraph TD; A-->B\n```",
      // A line after it, so the composer's fence closes before the end.
      "That is all.",
    ].join("\n\n")
  )
  await composer.press("Enter")
  const reply = card.locator("[data-quotable]").last()
  const looks = reply.getByRole("button", { name: "Quick Look", exact: true })
  await expect(looks).toHaveCount(3)
  const peek = page.locator("[data-peek]")

  // The system's save dialog, as the Person answers it: what it offered,
  // and a place in the test's folder.
  const saved = join(dir, "saved")
  mkdirSync(saved)
  const offered = async (name: string) => {
    const to = join(saved, name)
    await app.evaluate(({ dialog }, path) => {
      dialog.showSaveDialog = (async (...args: unknown[]) => {
        const options = args.at(-1) as { defaultPath?: string }
        ;(globalThis as { offered?: string }).offered = options.defaultPath
        return { canceled: false, filePath: path }
      }) as typeof dialog.showSaveDialog
    }, to)
    return to
  }

  const table = await offered("table.csv")
  // By the keys: the window's first diagram is drawn up to a second after
  // its words and moves the reply, so a press on the button may end on the
  // table, and is no click.
  await looks.nth(1).press("Enter")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Table")
  const save = peek.getByRole("button", { name: "Save", exact: true })
  await expect(save).toBeVisible()
  await expect(peek.getByRole("cell", { name: "1", exact: true })).toBeVisible()
  await page.screenshot({ path: "test-results/thread-save.png" })
  await save.click()
  await expect
    .poll(() => (existsSync(table) ? readFileSync(table, "utf8") : null))
    .toMatch(/^A,B\r?\n1,2/)
  expect(
    await app.evaluate(() => (globalThis as { offered?: string }).offered)
  ).toMatch(/[/\\]table\.csv$/)
  await expect(
    page
      .getByRole("region", { name: "Notifications" })
      .getByText("Saved", { exact: true })
  ).toBeVisible()

  const diagram = await offered("diagram.svg")
  await page.keyboard.press("Escape")
  await looks.nth(2).click()
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await peek.getByRole("button", { name: "Save", exact: true }).click()
  await expect
    .poll(() => (existsSync(diagram) ? readFileSync(diagram, "utf8") : ""))
    .toContain("<svg")
  // Nothing landed in the Project.
  expect(readdirSync(project)).toEqual([])
})
