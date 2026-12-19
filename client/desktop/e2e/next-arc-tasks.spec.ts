/**
 * The Tasks an Arc leads, a tab beside its chat in the new window (#3886;
 * #2742, row 69): it opens by itself once the Arc leads a Task, has them
 * in groups by how they stand, and a click opens one as a tab of the
 * Arc's card. An ordinary Task that leads others has no such tab. A
 * sub-agent's row opens it as a tab too, and says so (#4261). Its
 * pictures are `next-arc-tasks-*.png` and
 * `next-subagent-open-as-a-tab-*.png`, wide and narrow, dark and light.
 */
import { expect, test } from "@playwright/test"
import {
  addWork,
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

test("an Arc's Tasks tab has the Tasks it leads by how they stand, and a click opens one as a tab of its card; an ordinary Task has no such tab (#3886)", async () => {
  window = await startWindow()
  const { page } = window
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
  const sidebar = sidebarOf(page)
  const card = page.locator("[data-next-card]")
  const tab = card.getByRole("tab", { name: "Tasks", exact: true })
  const opens = card.getByRole("button", { name: "The Tasks it leads" })
  // Its line comes before the pointer is on the list, which then takes
  // no new line.
  await expect(sidebar.locator("[data-arc]")).toBeVisible()

  // An ordinary Task leads one, and has no tab and no button for it.
  await sidebar.getByRole("option", { name: /^Lead by hand,/ }).click()
  await expect(card.getByText("You said: Lead by hand")).toBeVisible()
  await expect(opens).toHaveCount(0)
  await expect(tab).toHaveCount(0)

  // An Arc that leads none has the way to it, and opens nothing itself.
  await sidebar.locator("[data-arc]").click()
  await expect(opens).toBeVisible()
  await expect(tab).toHaveCount(0)

  // Once it leads one, its tab opens, and leaves the focus in the chat.
  await start(arc, "Fix the build, await CI", "running")
  await expect(tab).toBeVisible()
  await expect(
    card.locator("[data-focused=true]").getByRole("log")
  ).toBeVisible()

  // Closed, it stays closed as the Arc goes on, and its button brings it
  // back.
  await card.getByRole("button", { name: "Close Tasks" }).click()
  await expect(tab).toHaveCount(0)
  await start(arc, "Read the logs, await them", "running")
  await expect(opens).toHaveText("2")
  await expect(tab).toHaveCount(0)
  await opens.click()
  await expect(tab).toHaveAttribute("aria-selected", "true")

  // Each stands in its group, by how its engine says it stands.
  await start(arc, "Write the release notes", "done")
  await start(arc, "Move the list, ask first", "running")
  await expect(opens).toHaveText("4")
  const group = (name: string) =>
    card.getByRole("region", { name, exact: true })
  await expect(group("Waiting on you")).toContainText("Move the list")
  await expect(group("Working")).toContainText("Fix the build")
  await expect(group("Done")).toContainText("Write the release notes")
  await expect(card.locator("[data-led]")).toHaveText([
    /Move the list/,
    /Read the logs/,
    /Fix the build/,
    /Write the release notes/,
  ])
  await leaveSidebar(page)
  await pictures(window, "next-arc-tasks")
  await page.setViewportSize({ width: 1440, height: 900 })

  // The keys on a row show what a click does in its time's place, Open as
  // a tab, as a sub-agent's row does (#4261). The window under test
  // matches no (hover: hover), so the keys, not the pointer.
  const move = card.locator("[data-led]", { hasText: "Move the list" })
  await move.focus()
  await page.keyboard.press("Shift+Tab")
  await page.keyboard.press("Tab")
  await expect(move.getByText("Open as a tab")).toBeVisible()
  await page.screenshot({ path: "test-results/next-arc-open-as-a-tab.png" })

  // A click opens the Task as a tab of the Arc's card, with its Question;
  // the list stays a tab.
  await move.click()
  await expect(
    card.getByRole("tab", { name: /^Move the list/ })
  ).toHaveAttribute("aria-selected", "true")
  await expect(card.getByRole("button", { name: /^Allow/ })).toBeVisible()
  await expect(card.getByText("You said: banda arc")).toBeVisible()
  await expect(tab).toBeVisible()
  await leaveSidebar(page)
  await pictures(window, "next-arc-tasks-open")
})

test("in the new window a sub-agent's row opens it as a tab of its Task's card, and says so; the old window still says Open beside (#4261)", async () => {
  window = await startWindow({
    old: true,
    env: { FAKE_AGENT_OUTLIVES_BY: "8000" },
  })
  const { page } = window
  const { thread, composer } = await firstThread(page)
  await composer.fill("sub-agents outlive")
  await composer.press("Enter")
  const name = "Read a.txt one line"
  // The old window is as it was. Shut again, the row is as it came.
  const old = thread.getByRole("button", { name, exact: true })
  await old.click()
  await expect(
    thread
      .locator("[data-slot=subagent]")
      .getByRole("button", { name: "Open beside", exact: true })
  ).toBeVisible()
  await old.click()
  await expect(old).toHaveAttribute("aria-expanded", "false")

  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 900 })
  const card = page.locator("[data-next-card]")
  const open = card
    .locator("[data-slot=subagent]")
    .getByRole("button", { name: "Open as a tab", exact: true })
  const row = card.getByRole("button", { name, exact: true })
  await expect(row).toHaveAttribute("aria-expanded", "false")
  await row.click()
  await expect(open).toBeVisible()
  await expect(
    card.getByRole("button", { name: "Open beside", exact: true })
  ).toHaveCount(0)
  await pictures(window, "next-subagent-open-as-a-tab")
  await page.setViewportSize({ width: 1440, height: 900 })
  await open.click()
  await expect(
    card.getByRole("tab", { name: /^Read a\.txt one line/ })
  ).toHaveAttribute("aria-selected", "true")
})
