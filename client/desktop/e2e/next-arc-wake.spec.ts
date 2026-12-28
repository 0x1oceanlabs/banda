/**
 * An Arc's wake line in the new window (#4613): Banda's own line, and after
 * it, muted, the title of the Task it is of, read by the window as its
 * Person does; the wake carried none of its words. Narrow, the line and the
 * title wrap as one text; it opens the Task; one renamed names the line
 * anew; a Task gone since shows the line alone. Its pictures are `next-arc-wake-*.png`.
 */
import { expect, test } from "@playwright/test"
import {
  addWork,
  call,
  leaveSidebar,
  pictures,
  send,
  sidebarOf,
  startWindow,
  tasksOf,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** No Person opened that turn: the line says so and when, then its words
 * (#5597). */
const LINE = /^Came by itself · \d.* · A Task of yours asks you$/

/** The cards the Person's `tasks` finds of `task`, across their Projects:
 * none of one gone, which it may refuse to read too. */
function cardsOf(window: Window, task: string): unknown[] {
  try {
    const found = call(window, "agents.tasks", {
      scope: "person",
      task,
      short: true,
    }) as { cards?: unknown[]; elsewhere?: unknown[] }
    return [...(found.cards ?? []), ...(found.elsewhere ?? [])]
  } catch {
    return []
  }
}

test("an Arc's wake line is followed by the title of the Task it is of, the two wrapping as one text, which opens it; one gone since shows the line alone (#4613)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "banda arc")
  await send(window, "read one")
  call(window, "agents.make_arc", {
    task: threadNamed(window, "banda arc")!.id,
    arc: true,
  })
  const sidebar = sidebarOf(page)
  await expect(sidebar.locator("[data-arc]")).toBeVisible()

  // A Task that asks its Person wakes the Arc, as their default lets.
  const words =
    "please ask first about the documentation site, chapter three of " +
    "the guide and the reference of each version since the first one"
  call(window, "agents.send", { harness: "fake", text: words, settings: null })
  const asking = () =>
    tasksOf(window!).find((task) => task.title.startsWith("please ask"))
  await expect.poll(() => asking()?.title ?? "").not.toBe("")
  const task = asking()!

  await sidebar.locator("[data-arc]").click()
  const card = page.locator("[data-next-card]")
  const line = card.getByText(LINE)
  const title = card.getByRole("button", { name: task.title, exact: true })
  await expect(line).toBeVisible({ timeout: 30_000 })
  await expect(title).toBeVisible()
  await leaveSidebar(page)
  await pictures(window, "next-arc-wake")

  // Narrow, the title goes on in the line's own text, over its lines, and
  // nothing of it is cut.
  await page.setViewportSize({ width: 480, height: 900 })
  await expect
    .poll(() => title.evaluate((one) => one.getClientRects().length))
    .toBeGreaterThan(1)
  const cut = await title.evaluate((one) => {
    for (let at = one.parentElement; at; at = at.parentElement) {
      if (at.matches("[data-next-card]")) return false
      if (at.scrollWidth > at.clientWidth && at.clientWidth > 0) return true
    }
    return false
  })
  expect(cut).toBe(false)
  await page.setViewportSize({ width: 1440, height: 900 })

  // Renamed as the line shows, it names it anew (#4750); then back.
  const rename = (to: string) =>
    call(window!, "agents.rename", { thread: task.id, title: to })
  rename("The guide")
  await expect(
    card.getByRole("button", { name: "The guide", exact: true })
  ).toBeVisible()
  rename(task.title)
  await expect(title).toBeVisible()

  // It opens the Task.
  await title.click()
  const opened = page.getByRole("region", { name: task.title, exact: true })
  await expect(opened).toBeVisible()

  // Gone since, the read finds it no more: the line alone, and no error.
  // A Task that asks is answered, and archived, before it is deleted.
  await opened.getByRole("button", { name: "Allow" }).first().click()
  await expect
    .poll(() => threadNamed(window!, task.title)?.latest?.state)
    .toBe("done")
  call(window, "agents.archive", { thread: task.id })
  call(window, "agents.delete", { task: task.id })
  await expect.poll(() => threadNamed(window!, task.title)).toBeUndefined()
  expect(cardsOf(window, task.id)).toEqual([])
  // Its title, shown before it went, reads it again as it is clicked: it
  // opens nothing, and the line is alone.
  await sidebar.locator("[data-arc]").click()
  await title.click()
  await expect(title).toHaveCount(0)
  await expect(card.getByText(LINE)).toBeVisible()
  // Shown again, it reads none: the line alone.
  await sidebar.getByRole("option", { name: /^read one,/ }).click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await sidebar.locator("[data-arc]").click()
  await expect(card.getByText(LINE)).toBeVisible()
  await expect(title).toHaveCount(0)
  await leaveSidebar(page)
  await pictures(window, "next-arc-wake-gone")
})
