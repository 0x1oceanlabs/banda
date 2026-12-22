/**
 * An Arc's chat in the new window (#3881; ADR 0187, decision 6): a
 * messenger with an assistant, its messages in bubbles beside its orb and
 * what it did one line over them. A Task's chat stays as it is. Its
 * pictures are `next-arc-*.png`, wide and narrow, in the dark and the
 * light.
 */
import { expect, type Locator, test } from "@playwright/test"
import {
  addWork,
  call,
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

/** How far `at` reaches, on the page. */
async function sides(at: Locator) {
  const box = (await at.boundingBox())!
  return { left: box.x, right: box.x + box.width, top: box.y }
}

test("an Arc's chat has its messages in bubbles beside its orb, what it did one line over them, and a long answer as wide as the chat; a Task's has none of it (#3881)", async () => {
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
  const card = page.locator("[data-next-card]")
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  const orbs = card.locator("[data-chat] [data-slot=arc-orb]")
  const bubbles = card.locator("[data-chat] [data-slot=bubble-content]")
  // Its line comes before the pointer is on the list, which then takes
  // no new line.
  await expect(sidebar.locator("[data-arc]")).toBeVisible()

  // A Task's: the Person's bubble alone, and no orb.
  await sidebar.getByRole("option", { name: /^read one,/ }).click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await expect(bubbles).toHaveCount(1)
  await expect(orbs).toHaveCount(0)

  // An Arc's: what it said is in a bubble that hugs its words, its orb at
  // the left of it.
  await sidebar.locator("[data-arc]").click()
  const reply = bubbles.filter({ hasText: "You said: banda arc" })
  await expect(reply).toBeVisible()
  await expect(orbs).toHaveCount(1)
  // So is its head, by its name.
  await expect(card.locator("header [data-slot=arc-orb]")).toBeVisible()
  await expect(
    card
      .getByRole("region", { name: "banda arc", exact: true })
      .locator("header > [data-slot=banda-mark]")
  ).toHaveCount(1)
  const face = sidebar.locator("[data-arc] > [data-slot=banda-mark]")
  await expect(face.locator("[data-slot=arc-orb]")).toBeVisible()
  await expect(face).toHaveAttribute("data-calm", "")
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "Write to banda arc. It can start Tasks and lead them"
  )
  const short = await sides(reply)
  expect((await sides(orbs)).right).toBeLessThanOrEqual(short.left)

  // What it did is one line over its answer, which is as wide as the chat.
  await box.fill("toil")
  await box.press("Enter")
  const worked = card.getByRole("button", { name: /^Worked/ }).last()
  await expect(worked).toHaveAccessibleName(/edited/, { timeout: 30_000 })
  await expect(orbs).toHaveCount(2)
  await expect(
    card.locator("[data-chat] [data-slot=banda-mark] [data-slot=arc-orb]")
  ).toHaveCount(1)
  await expect(orbs.last().locator("..")).toHaveAttribute(
    "data-slot",
    "banda-mark"
  )
  const long = bubbles.last()
  const wide = await sides(long)
  const did = await sides(worked)
  expect(did.top).toBeLessThan(wide.top)
  expect(wide.left).toBe(short.left)
  expect(wide.right).toBeGreaterThan(short.right)
  // The orb is beside the line, the first of what it did.
  expect((await sides(orbs.last())).top).toBeLessThan(wide.top)
  await leaveSidebar(page)
  await pictures(window, "next-arc")
  // Its steps open under the line.
  await worked.click()
  await pictures(window, "next-arc-open")
})

test("a message in an Arc's chat answers one it names: a line over the composer says which, its bubble quotes it, and the Agent reads it first (#2742, row 68)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "banda arc")
  call(window, "agents.make_arc", {
    task: threadNamed(window, "banda arc")!.id,
    arc: true,
  })
  const card = page.locator("[data-next-card]")
  await sidebarOf(page).locator("[data-arc]").click()
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  const messages = card.locator("[data-chat] [data-slot=message]")
  // Reply, from a message's buttons as the pointer is on it.
  const replyTo = async (message: Locator) => {
    await message.hover()
    await message.getByRole("button", { name: "Reply", exact: true }).click()
  }
  await replyTo(messages.filter({ hasText: "You said: banda arc" }).last())
  const line = card.getByRole("group", { name: "Reply" })
  await expect(line).toHaveText(/Reply to banda arc: You said: banda arc/)
  await expect(box).toBeFocused()
  await box.fill("seats")
  await leaveSidebar(page)
  await pictures(window, "next-arc-replying", [1440])

  await box.press("Enter")
  await expect(line).toHaveCount(0)
  const mine = messages.filter({ hasText: /seats/ }).first()
  await expect(mine).toContainText("banda arc: You said: banda arc")
  // Its Harness read what it answers before its words.
  await expect(card.getByText(/In reply to:/)).toBeVisible({ timeout: 30_000 })
  await pictures(window, "next-arc-reply", [1440])

  // Dropped, its line goes.
  await replyTo(mine)
  await card.getByRole("button", { name: "Don't reply" }).click()
  await expect(line).toHaveCount(0)
})

test("a Person reacts to a message in an Arc's chat: React under the pointer opens the six, and a chip with its count stands under the message until taken back (#2742, rows 68 and 81)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "banda arc")
  call(window, "agents.make_arc", {
    task: threadNamed(window, "banda arc")!.id,
    arc: true,
  })
  const card = page.locator("[data-next-card]")
  await sidebarOf(page).locator("[data-arc]").click()
  const answer = card
    .locator("[data-chat] [data-slot=message]")
    .filter({ hasText: "You said: banda arc" })
    .last()
  await answer.hover()
  await answer.getByRole("button", { name: "React", exact: true }).click()
  const six = page.getByRole("dialog", { name: "Reactions" })
  await expect(six.getByRole("button")).toHaveCount(6)
  await leaveSidebar(page)
  await answer.hover()
  await pictures(window, "next-arc-reacting", [1440])

  await six.getByRole("button", { name: "👍" }).click()
  const chip = answer.getByRole("button", { name: "👍 1" })
  await expect(chip).toHaveAttribute("aria-pressed", "true")
  await page.mouse.move(0, 0)
  await pictures(window, "next-arc-reacted", [1440])

  // Its own chip takes it back.
  await chip.click()
  await expect(answer.locator("[data-slot=reactions]")).toHaveCount(0)
})
