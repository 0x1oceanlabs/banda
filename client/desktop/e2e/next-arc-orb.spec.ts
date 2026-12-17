/**
 * A Task an Arc leads, in the new window's list (#3188; #2742, row 4): a
 * small orb before its Project's sign, the Arc's name in its tip. A Task
 * an ordinary Task started has none, and the Arc's own Tasks tab, which
 * says it already, draws none. Its pictures are `next-arc-orb-*.png`, wide
 * and narrow, in the dark and the light.
 */
import { expect, test } from "@playwright/test"
import {
  agentCalls,
  call,
  firstThread,
  leaveSidebar,
  passOf,
  pictures,
  send,
  sidebarOf,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

test("a Task an Arc leads has the Arc's orb before its sign, named in its tip; one a Task started has none, nor has the Arc's own Tasks tab (#3188)", async () => {
  window = await startWindow()
  const { page } = window
  await firstThread(page)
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
  window.banda("act", "window.next")
  const sidebar = sidebarOf(page)
  const orbOf = (name: RegExp) =>
    sidebar.getByRole("option", { name }).locator('[data-slot="arc-orb"]')

  // Each the Arc leads has its orb, named in its tip, and is heard as led.
  for (const name of [/^Fix the build/, /^Write the release notes/]) {
    await expect(orbOf(name)).toHaveCount(1)
    await expect(orbOf(name).locator("..")).toHaveAttribute(
      "title",
      "banda arc leads it"
    )
  }
  await expect(
    sidebar.getByRole("option", { name: /^Write the release notes/ })
  ).toHaveAccessibleDescription(/Led by banda arc/)
  // One an ordinary Task started has none.
  await expect(orbOf(/^Read the docs/)).toHaveCount(0)

  // The Arc's own Tasks tab says it leads them, and draws no orb.
  await sidebar.locator("[data-arc]").click()
  const card = page.locator("[data-next-card]")
  await expect(card.locator("[data-led]")).toHaveCount(2)
  await expect(card.locator('[data-led] [data-slot="arc-orb"]')).toHaveCount(0)
  await leaveSidebar(page)
  await pictures(window, "next-arc-orb")

  // Narrow, the list stands across the window in the card's place, with
  // the orbs as wide; a wide window would put the card back.
  await page.setViewportSize({ width: 728, height: 900 })
  await page.getByRole("button", { name: /^Back to the list/ }).click()
  await expect(orbOf(/^Write the release notes/)).toBeVisible()
  // The card under it is not drawn: on glass it would show through.
  await expect(page.locator("[data-next-card]")).toBeHidden()
  await pictures(window, "next-arc-orb-side", [728])
})
