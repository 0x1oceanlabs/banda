/**
 * The Tasks an Arc leads, a tab beside its chat in the new window (#3886;
 * #2742, row 69): it opens by itself once the Arc leads a Task, has them
 * in groups by how they stand, and a click opens one beside the Arc. An
 * ordinary Task that leads others has no such tab. Its pictures are
 * `next-arc-tasks-*.png`, wide and narrow, in the dark and the light.
 */
import { copyFileSync, existsSync, mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  agentCalls,
  call,
  firstThread,
  leaveSidebar,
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

/** The pass of the session that opened last, kept: the next writes its
 * own in its place. */
async function passOf({ dir }: Window) {
  const pass = mkdtempSync(join(tmpdir(), "banda-leads-"))
  await expect.poll(() => existsSync(join(dir, "mcp.json"))).toBe(true)
  copyFileSync(join(dir, "mcp.json"), join(pass, "mcp.json"))
  return pass
}

test("an Arc's Tasks tab has the Tasks it leads by how they stand, and a click opens one beside it; an ordinary Task has no such tab (#3886)", async () => {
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
  window.banda("act", "window.next")
  const sidebar = sidebarOf(page)
  const card = page.locator("[data-next-card]")
  const tab = card.getByRole("tab", { name: "Tasks", exact: true })
  const opens = card.getByRole("button", { name: "The Tasks it leads" })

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

  // A click opens the Task beside the Arc, with its Question; the list
  // stays a tab.
  await card.locator("[data-led]", { hasText: "Move the list" }).click()
  await expect(
    card.getByRole("tab", { name: /^Move the list/ })
  ).toHaveAttribute("aria-selected", "true")
  await expect(card.getByRole("button", { name: /^Allow/ })).toBeVisible()
  await expect(card.getByText("You said: banda arc")).toBeVisible()
  await expect(tab).toBeVisible()
  await leaveSidebar(page)
  await pictures(window, "next-arc-tasks-open")
})
