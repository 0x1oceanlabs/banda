/**
 * Move to Project and Later in an Arc's menu (ADR 0227, decision 9): put
 * off, it is stopped, which the picker says, and told as it wakes; moved, it
 * hears in its new Project at once. Its pictures are `next-arc-menu-*.png`,
 * `next-arc-later-*.png` and `next-arc-move-*.png`, wide and narrow, dark
 * and light.
 */
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  addWork,
  call,
  pictures,
  projectId,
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

test("an Arc put off hears nothing till it wakes, and one moved hears at once where it went (ADR 0227, decision 9)", async () => {
  window = await startWindow()
  const { page, banda, dir } = window
  await addWork(window)
  await send(window, "banda arc")
  const arc = threadNamed(window, "banda arc")!.id
  call(window, "agents.make_arc", { task: arc, arc: true })
  const site = join(dir, "root", "Site")
  mkdirSync(site, { recursive: true })
  const { id } = JSON.parse(banda("project", "add", site)).ok as { id: string }

  const sidebar = sidebarOf(page)
  const line = sidebar.locator("[data-arc]").filter({ hasText: "banda arc" })
  const menu = page.getByRole("menu", { name: "Arc menu" })
  const act = async (name: string) => {
    await line.click({ button: "right" })
    await menu.getByRole("menuitem", { name, exact: true }).click()
  }
  /** How often it was told of a Task, in the Project it is in. */
  const told = (project: string) => {
    const asked = JSON.stringify({ thread: arc })
    const said = banda(
      ...["call", "agents.task", "--project", project, "--params", asked]
    )
    return (said.match(/came to your turn/g) ?? []).length
  }
  const work = projectId(window, "Work")
  /** A Task of Work that fails, which calls its Person. */
  const fails = async (text: string) => {
    call(window!, "agents.send", { harness: "fake", text, settings: null })
    const state = () => threadNamed(window!, text)?.latest?.state
    await expect.poll(state).toBe("failed")
  }

  // Another width closes the menu, so each opens its own.
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 900 })
    await line.click({ button: "right" })
    await expect(menu).toBeVisible()
    await pictures(window, "next-arc-menu", [width])
    if (width === 1440) await page.keyboard.press("Escape")
    await expect(menu).toHaveCount(0)
  }

  await act("Later…")
  const says = page.getByText(
    "Its Tasks go on. It hears of them when it wakes."
  )
  await expect(says).toBeVisible()
  await pictures(window, "next-arc-later", [1440, 390])
  await page.getByRole("option", { name: /^Someday/ }).click()
  await expect(says).toHaveCount(0)
  await expect(line).toBeVisible()
  await fails("fail the first")
  await page.waitForTimeout(1500)
  expect(told(work)).toBe(0)
  await act("Wake now")
  await expect.poll(() => told(work)).toBe(1)

  await line.click({ button: "right" })
  await menu.getByRole("menuitem", { name: "Move to Project" }).click()
  await page
    .getByRole("menu")
    .last()
    .getByRole("menuitem", { name: /Site$/ })
    .click()
  const dialog = page.getByRole("dialog", { name: "Move Arc" })
  await expect(dialog).toContainText(
    "Its Memory and goals go along. The Tasks it leads stay, and it leads them still."
  )
  await expect(dialog).not.toContainText("sleeps when its machine does")
  await pictures(window, "next-arc-move", [1440, 390])
  await dialog.getByRole("button", { name: "Move", exact: true }).click()
  await expect(dialog).toHaveCount(0)
  await expect(line).toBeVisible()
  await expect.poll(() => told(id)).toBe(1)
  await fails("fail the second")
  await expect.poll(() => told(id)).toBe(2)
})
