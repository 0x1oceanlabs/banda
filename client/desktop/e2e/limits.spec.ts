import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { codexEntry } from "./limits"
import { atDoor, draftTask, startWindow, type Window } from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("the limits widget follows the machine, lists its accounts, changes its look, and hides with reading off", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  const widget = page.getByRole("button", { name: /^Usage limits:/ })
  await expect(widget).toHaveCount(0)
  let config = codexEntry(dir, "p@example.com", 85)
  writeFileSync(join(dir, "config/harnesses.toml"), config)
  window.banda("call", "harnesses.limits", "--params", '{"read":true}')
  await expect(widget).toBeVisible()
  const ring = widget.locator("[data-slot=ring-meter]")
  await expect
    .poll(() =>
      ring.evaluate((el) => {
        const sample = document.createElement("span")
        sample.style.color = "var(--warning)"
        document.body.append(sample)
        const same =
          getComputedStyle(el).color === getComputedStyle(sample).color
        sample.remove()
        return same
      })
    )
    .toBe(true)
  await expect(widget).toHaveAttribute("title", /^Codex 85% · resets in/)
  await widget.click()
  const popup = page.getByRole("dialog", { name: "Usage limits" })
  await expect(
    popup.getByRole("meter", { name: "Weekly used" })
  ).toHaveAttribute("aria-valuenow", "85")
  // The only account of its Harness is one line, which says that it runs
  // out early and opens the rest.
  await expect(popup.getByText(/^At this pace, out .* early$/)).toBeVisible()
  await expect(popup.getByRole("heading", { name: "Codex" })).toHaveCount(0)
  await popup.locator("summary").click()
  await expect(popup.getByText("Pro 200", { exact: true })).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(popup).toBeHidden()
  await expect(widget).toBeFocused()
  // Its Usage comes as the Sheet over the tiles, never as a tile (ADR
  // 0102, decision 5).
  await widget.click()
  await popup.getByRole("button", { name: "Usage →" }).click()
  const usage = page.locator("[data-sheet]")
  await expect(usage).toHaveAttribute("aria-label", "Usage")
  await expect(usage.getByText(/^Pro 200/)).toBeVisible()
  await expect(page.locator("section[data-tile]")).toHaveCount(1)
  await page.keyboard.press("Escape")
  await expect(usage).toHaveCount(0)
  config += codexEntry(dir, "w@example.com", 100, {
    id: "codex-work",
    name: "Work account",
  })
  writeFileSync(join(dir, "config/harnesses.toml"), config)
  window.banda("call", "harnesses.limits", "--params", '{"read":true}')
  // One account out while the other has room: the bar shows the room, and
  // the popover when the other is back, with no meter.
  await widget.click()
  await expect(popup.getByRole("heading", { name: "Codex" })).toBeVisible()
  await expect(widget).toHaveAttribute("title", /^Codex 85% · resets in/)
  await expect(popup.getByRole("meter")).toHaveCount(1)
  await expect(popup.getByText("Work account", { exact: true })).toBeVisible()
  await expect(popup.getByText(/^back in 3d/)).toBeAttached()
  await expect(popup).toHaveCSS("opacity", "1")
  await page.screenshot({ path: test.info().outputPath("limits.png") })
  await page.keyboard.press("Escape")
  // Its card ends with the way to its settings, in Edit bar, and a
  // right-click there starts Edit bar, as on any widget (#3926).
  const list = () => readFileSync(join(dir, "config/harnesses.toml"), "utf8")
  await widget.click()
  await popup.getByRole("button", { name: "Widget settings" }).click()
  await expect(popup).toHaveCount(0)
  const tray = page.getByRole("group", { name: "Edit bar" })
  if (atDoor()) {
    // A tab has no Edit bar, where a widget's own settings are (#4642,
    // #4662): it says why, and nothing is written.
    await expect(
      page.getByText("This belongs to the window on", { exact: false })
    ).toBeVisible()
    await expect(tray).toHaveCount(0)
    await page.keyboard.press("Escape")
    await expect(popup).toHaveCount(0)
  } else {
    await expect(tray).toBeVisible()
    const card = page.getByRole("dialog", { name: "Limits", exact: true })
    const looks = card.getByRole("combobox", { name: "Shows" })
    const pick = async (name: string) => {
      await looks.click()
      await page.getByRole("option", { name, exact: true }).click()
    }
    // The ring until another is picked (ADR 0223).
    await expect(looks).toContainText("Ring")
    // Its card picks the look, and writes it to the file.
    await pick("Share")
    await expect.poll(list).toMatch(/look = "number"/)
    await expect(widget).toHaveText("85%")
    await pick("Share of each Agent")
    await expect.poll(list).toMatch(/look = "providers"/)
    // The widget says so at once, under the card still open.
    const limits = page.locator("[data-widget='harnesses.limits']")
    await expect(limits).toContainText(/Codex\s*85%/)
    await expect(card).toHaveCSS("opacity", "1")
    await page.screenshot({ path: "test-results/next-bar-limits-1440.png" })
    await page.keyboard.press("Escape")
    await expect(card).toHaveCount(0)
    await expect(tray).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(tray).toHaveCount(0)
    await widget.click({ button: "right" })
    await expect(tray).toBeVisible()
    await expect(page.getByRole("menuitemradio")).toHaveCount(0)
    await tray.getByRole("button", { name: "Done" }).click()
  }
  // At a door nothing was written of the look, so the file has no table yet.
  if (atDoor()) config += "\n[limits]\nread = false\n"
  else config = list().replace("[limits]\n", "[limits]\nread = false\n")
  writeFileSync(join(dir, "config/harnesses.toml"), config)
  // Opening asks for a new snapshot too, so reading off hides it without a reload.
  await widget.click()
  await expect(widget).toHaveCount(0)
})
