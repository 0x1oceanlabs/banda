/**
 * A Task an Arc leads, in the new window's list (#3188; #2742, row 4): a
 * Project Sign names the Arc in its tip (ADR 0206). A Task
 * an ordinary Task started has no orb, and the Arc's own Tasks tab, which
 * says it already, draws none. Its pictures are `next-arc-orb-*.png`, wide
 * and narrow, in the dark and the light. With "Show Arc's Tasks in the
 * sidebar" off (row 17), they leave the list: `next-arc-tasks-setting-*`;
 * the Arc's line then shows the mark of one that calls (#4106):
 * `next-arc-calls-*`.
 */
import { expect, test } from "@playwright/test"
import {
  addWork,
  agentCalls,
  call,
  leaveSidebar,
  passOf,
  pictures,
  send,
  sidebarOf,
  startWindow,
  toSection,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** A window whose Arc leads two Tasks, one at work and one done, beside
 * a Task an ordinary Task started, in the new window. */
async function led(): Promise<Window> {
  window = await startWindow()
  await addWork(window)
  await send(window, "banda arc")
  const arc = { dir: await passOf(window) }
  await send(window, "Lead by hand")
  const task = { dir: await passOf(window) }
  const start = async (by: { dir: string }, text: string, state: string) => {
    const sent = await agentCalls(by, "send", { harness: "fake", text })
    expect(sent.isError).toBeFalsy()
    await expect
      .poll(() => threadNamed(window!, text)?.latest?.state)
      .toBe(state)
  }
  await start(task, "Read the docs", "done")
  call(window, "agents.make_arc", {
    task: threadNamed(window, "banda arc")!.id,
    arc: true,
  })
  await start(arc, "Fix the build, await CI", "running")
  await start(arc, "Write the release notes", "done")
  return window
}

test("a Task an Arc leads names the Arc on its Project Sign without an extra orb; one a Task started has none, nor has the Arc's own Tasks tab (#3188)", async () => {
  const shown = await led()
  const { page } = shown
  const sidebar = sidebarOf(page)
  const orbOf = (name: RegExp) =>
    sidebar.getByRole("option", { name }).locator('[data-slot="arc-orb"]')

  // Both card sizes keep the lead in the Sign's tip and spoken description.
  for (const name of [/^Fix the build/, /^Write the release notes/]) {
    const row = sidebar.getByRole("option", { name })
    await expect(orbOf(name)).toHaveCount(0)
    await expect(row.locator('[title$="banda arc leads it"]')).toBeVisible()
    await expect(row).toHaveAccessibleDescription(/Led by banda arc/)
  }
  // One an ordinary Task started names no leader.
  await expect(orbOf(/^Read the docs/)).toHaveCount(0)
  await expect(
    sidebar
      .getByRole("option", { name: /^Read the docs/ })
      .locator('[title$="leads it"]')
  ).toHaveCount(0)

  // The Arc's own Tasks tab says it leads them, and draws no orb.
  await sidebar.locator("[data-arc]").click()
  const card = page.locator("[data-next-card]")
  await expect(card.locator("[data-led]")).toHaveCount(2)
  await expect(card.locator('[data-led] [data-slot="arc-orb"]')).toHaveCount(0)
  await expect(card.locator('[data-led] [title$="leads it"]')).toHaveCount(0)
  await leaveSidebar(page)
  await pictures(shown, "next-arc-orb")

  // Narrow, the list stands across the window in the card's place, with
  // the same tip as wide. A wide window would put the card back.
  await page.setViewportSize({ width: 728, height: 900 })
  await page.getByRole("button", { name: /^Back to the list/ }).click()
  await expect(
    sidebar
      .getByRole("option", { name: /^Write the release notes/ })
      .locator('[title$="banda arc leads it"]')
  ).toBeVisible()
  // The card under it is not drawn: on glass it would show through.
  await expect(page.locator("[data-next-card]")).toBeHidden()
  await pictures(shown, "next-arc-orb-side", [728])
})

test("Show Arc's Tasks in the sidebar, off in the settings, takes the Tasks an Arc leads out of the list, and the Arc's Tasks still show them (#2742, row 17)", async () => {
  const shown = await led()
  const { page } = shown
  const sidebar = sidebarOf(page)
  const task = (name: RegExp) => sidebar.getByRole("option", { name })
  await expect(task(/^Write the release notes/)).toHaveCount(1)

  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Sidebar")
  const row = settings.locator('[data-key="arcs.tasks"]')
  await expect(row).toContainText("Show Arc's Tasks in the sidebar")
  const shows = row.getByRole("switch")
  await expect(shows).toHaveAttribute("aria-checked", "true")
  await shows.click()
  await expect(shows).toHaveAttribute("aria-checked", "false")
  await row.scrollIntoViewIfNeeded()
  await pictures(shown, "next-arc-tasks-setting")

  // Out of the list, the ordinary Task's child stays; the Arc's line and
  // its own Tasks tab still have them.
  await expect(task(/^Write the release notes/)).toHaveCount(0)
  await expect(task(/^Fix the build/)).toHaveCount(0)
  await expect(task(/^Read the docs/)).toHaveCount(1)

  // The Arc's line shows the mark of the one that calls, done; a click on
  // it opens that Task.
  const calls = sidebar.locator("[data-arc-calls]")
  await expect(calls).toHaveAttribute(
    "title",
    "Write the release notes asks you"
  )
  await expect(sidebar.locator("[data-arc]")).toHaveAccessibleDescription(
    "Write the release notes asks you"
  )
  await page.keyboard.press("Escape")
  await expect(settings).toBeHidden()
  await leaveSidebar(page)
  await pictures(shown, "next-arc-calls")
  await calls.click()
  await expect(page.locator("[data-next-card]")).toContainText(
    "Write the release notes"
  )
  await sidebar.locator("[data-arc]").click()
  await expect(page.locator("[data-next-card] [data-led]")).toHaveCount(2)

  // On again, they are back. A click in the list took Settings away.
  await page.keyboard.press("Alt+Comma")
  await toSection(settings, "Sidebar")
  await shows.click()
  await expect(task(/^Write the release notes/)).toHaveCount(1)
})
