/**
 * A Project not trusted, in the new window (ADR 0098, decision 16, as
 * amended on 2026-12-17; #4008): a line over the composer of its own
 * Tasks says so, whose Trust… opens the trust card by it and whose Not now
 * leaves a dot on the mode, whose menu says it first. The old window says
 * nothing of it. Its pictures are `next-trust-*.png`, wide and narrow, in
 * the dark and the light.
 */
import { expect, test } from "@playwright/test"
import {
  firstThread,
  pictures,
  projectId,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** What the line says, and the menu after it: that its Agents reach no
 * GitHub is said where the fence holds. */
const SAID =
  /^Work isn't trusted\.? ?Its Agents use only your settings here(, and can't reach GitHub)?\./

test("a Task of a Project not trusted says so over its composer: Trust… opens the trust card by it, Not now leaves a dot on the mode, whose menu says it first and trusts it (#4008)", async () => {
  test.setTimeout(180_000)
  window = await startWindow({ old: true })
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill("Price the table")
  await composer.press("Enter")
  await expect
    .poll(() => threadNamed(window, "Price the table")?.id)
    .toBeTruthy()
  const project = projectId(window, "Work")
  const trust = (trusted: boolean) =>
    window.banda(
      "call",
      "projects.trust",
      "--params",
      JSON.stringify({ project, trusted })
    )
  const trusted = () =>
    (
      JSON.parse(window.banda("call", "projects.list")) as {
        ok: { id: string; trusted: boolean }[]
      }
    ).ok.find((one) => one.id === project)?.trusted
  trust(false)
  await expect.poll(trusted).toBe(false)
  // The old window has no card of it in Your turn, and no line.
  await expect(page.locator("[data-project-card]")).toHaveCount(0)
  await expect(page.getByRole("group", { name: "Trust" })).toHaveCount(0)

  window.banda("act", "window.next")
  const card = page.locator("[data-next-card]")
  const line = card.getByRole("group", { name: "Trust" })
  await expect(line).toHaveText(SAID)
  await expect(line).toContainText("Trust…Not now")
  const mode = card.getByRole("button", { name: /^Mode: / })
  await expect(mode.locator("[data-untrusted]")).toHaveCount(0)
  await pictures(window, "next-trust-line")

  // Trust… opens the trust card by the line: what trust gives, a line
  // each, and what works without it.
  await line.getByRole("button", { name: "Trust…" }).click()
  const trustCard = page.getByRole("dialog", { name: "Trust Work?" })
  await expect(trustCard).toContainText(
    "Load its own settings, hooks and MCP servers"
  )
  await expect(trustCard).toContainText("Push and open pull requests")
  await expect(trustCard).toContainText("Manage Tasks and Projects, as you do")
  await expect(trustCard).toContainText(
    "Without it they still read and change its files, with your own settings."
  )
  const [at, by] = await Promise.all([
    trustCard.boundingBox(),
    line.boundingBox(),
  ])
  // It stands over the line, as the composer is at the foot.
  expect(at!.y + at!.height).toBeLessThanOrEqual(by!.y + 1)
  await pictures(window, "next-trust-card")

  // Not now puts the line off, and the engine still does not trust it:
  // a dot on the mode says it.
  await trustCard.getByRole("button", { name: "Not now" }).click()
  await expect(trustCard).toBeHidden()
  await expect(line).toHaveCount(0)
  expect(trusted()).toBe(false)
  await expect(mode).toHaveAccessibleName(/, Work isn't trusted$/)
  await expect(mode.locator("[data-untrusted]")).toBeVisible()

  // The mode's menu says it first, and trusts it from there.
  await mode.click()
  const menu = page.getByRole("menu")
  await expect(menu.locator("[data-untrusted-said]")).toHaveText(SAID)
  await pictures(window, "next-trust-later")
  await menu.getByRole("menuitem", { name: "Trust Work…" }).click()
  await expect(trustCard).toBeVisible()
  await trustCard.getByRole("button", { name: "Trust Work" }).click()
  await expect(trustCard).toBeHidden()
  await expect.poll(trusted).toBe(true)
  await expect(mode).not.toHaveAccessibleName(/isn't trusted/)
  await expect(mode.locator("[data-untrusted]")).toHaveCount(0)
})
