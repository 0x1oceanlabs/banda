/**
 * The Agent's own modes in the new window's mode menu (ADR 0200, road 2;
 * #3818): its names and lines, each by its shield's icon, what Banda adds
 * of Full access once under them, and Banda's Plan beside them. The fake
 * Agent says Claude Code's modes with its first turn. Its pictures are
 * `next-modes-*.png`, wide and narrow, in the dark and the light.
 */
import { expect, test } from "@playwright/test"
import { firstThread, pictures, startWindow, type Window } from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("the mode menu of a Task is the Agent's own modes, by its names and lines, with Banda's word on Full access under them and Plan beside them (ADR 0200)", async () => {
  test.setTimeout(180_000)
  window = await startWindow({ old: true })
  const { page } = window
  await firstThread(page)
  window.banda("act", "window.next")
  const card = page.locator("[data-next-card]")
  const composer = card.getByRole("textbox", { name: "Message to Fake AI" })
  const mode = (name: string) =>
    card.getByRole("button", { name: `Mode: ${name}` })
  // Before the Agent said its modes, Banda's.
  await expect(mode("Supervised")).toBeVisible()
  await composer.fill("which settings")
  await composer.press("Enter")
  await expect(card.getByText("Mode default, model fast")).toBeVisible()

  await mode("Manual").click()
  await expect(page.getByRole("menuitemradio")).toHaveText([
    "ManualAlways ask before making changes",
    "Accept editsAutomatically accept all file edits",
    "AutoClaude handles permission decisions",
    "Bypass permissionsAccepts all permissions",
  ])
  await expect(
    page.getByRole("menuitemradio", { name: /^Manual/ })
  ).toHaveAttribute("aria-checked", "true")
  await expect(
    page.getByRole("menuitem", {
      name: /^In Bypass permissions, this Agent is you, in Banda too\./,
    })
  ).toBeVisible()
  const plan = page.getByRole("menuitemcheckbox", { name: /^Plan/ })
  await expect(plan).toContainText("Shift+Tab")
  await pictures(window, "next-modes")

  // Its own pick runs, and the button says it by the Agent's name.
  await page.getByRole("menuitemradio", { name: /^Auto/ }).click()
  await expect(mode("Auto")).toBeVisible()
  await composer.fill("which settings now")
  await composer.press("Enter")
  await expect(card.getByText(/^Mode auto, model fast/)).toBeVisible()

  // Plan, from the menu, is the composer's Plan.
  await mode("Auto").click()
  await page.getByRole("menuitemcheckbox", { name: /^Plan/ }).click()
  await expect(
    card.getByRole("button", { name: "Plan", exact: true })
  ).toBeVisible()
})
