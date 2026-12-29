/**
 * An Arc's chat in the new window (#5597; ADR 0187, decision 6): a talk
 * with an assistant. Its face and one line of words are its head, it
 * speaks in plain text with one line of work after its words, and its
 * message box is one row. A Task's chat stays as it is. Its pictures are
 * `next-arc-*.png`, wide and narrow, in the dark and the light.
 */
import { expect, type Locator, test } from "@playwright/test"
import {
  addWork,
  call,
  leaveSidebar,
  pictures,
  send,
  sidebarOf,
  sized,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

test("an Arc's head is its face with one line of words, it speaks with no bubble, and what it did is one line after its words; a Task's chat has none of it (#5597)", async () => {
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
  // The Task's own chat, hidden beside it, keeps its bubble.
  const bubbles = card.locator("[data-chat] [data-slot=bubble-content]:visible")
  const says = card.locator("header [data-head-mark=arc]")
  const face = card.locator(
    "header [data-head-mark] [data-slot=banda-mark]:visible"
  )
  // Its line comes before the pointer is on the list, which then takes
  // no new line.
  await expect(sidebar.locator("[data-arc]")).toBeVisible()

  // A Task's head says its word and time under the pointer on its Mark,
  // and is 44 high, as an Arc's.
  await sidebar.getByRole("option", { name: /^read one,/ }).click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await expect(says).toHaveCount(0)
  const task = card.getByRole("region", { name: "read one", exact: true })
  await expect(task.locator("header")).toHaveCSS("height", "44px")
  await expect(task.locator("header [data-head-mark]")).toHaveAttribute(
    "title",
    /^Open/
  )
  // Its name, written anew, takes the head's free room.
  await task.getByRole("button", { name: "read one" }).dblclick()
  const field = task.getByRole("textbox", { name: "Title" })
  await expect
    .poll(async () => (await field.boundingBox())?.width)
    .toBeGreaterThan(300)
  await field.press("Escape")

  // An Arc's is its face, its name and how it stands.
  await sidebar.locator("[data-arc]").click()
  const reply = card.getByText("You said: banda arc")
  await expect(reply).toBeVisible()
  await expect(says).toHaveAttribute("title", "Here")
  await expect(face.locator("[data-slot=arc-orb]")).toBeVisible()
  expect((await face.boundingBox())!.width).toBe(24)
  const head = card
    .getByRole("region", { name: "banda arc", exact: true })
    .locator("header")
  await expect(head).toHaveCSS("height", "44px")
  await expect(head).not.toContainText(/Open|Done/)
  // One face: none beside its words, which stand in no bubble.
  await expect(card.locator("[data-chat] [data-slot=arc-orb]")).toHaveCount(0)
  await expect(bubbles).toHaveCount(1)
  await expect(box).toHaveAttribute("aria-placeholder", "Write to banda arc…")

  // At work its head says what it does; done, one line after its words
  // says how long it worked, and its files are inside.
  // Paced: with no pause its whole turn can pass between two looks.
  await box.fill("toil paced")
  await box.press("Enter")
  await expect(says).not.toHaveAttribute("title", "Here")
  const worked = card.getByRole("button", { name: /^Worked/ }).last()
  await expect(worked).toBeVisible({ timeout: 30_000 })
  await expect(worked).not.toHaveAccessibleName(/edited/)
  await expect(says).toHaveAttribute("title", "Here")
  const words = card.locator("[data-chat] [data-quotable]:visible").last()
  const top = async (at: Locator) => (await at.boundingBox())!.y
  expect(await top(worked)).toBeGreaterThan(await top(words))
  // In the row of its actions, which the pointer still reaches there.
  await words.hover()
  const answer = card.locator("[data-chat] [data-slot=message]:visible").last()
  const answers = answer.getByRole("button", { name: "Reply", exact: true })
  // Its words stand 6 px under the reply's (#5698), so by their middles.
  const middle = async (at: Locator) => {
    const box = (await at.boundingBox())!
    return box.y + box.height / 2
  }
  await expect
    .poll(async () =>
      Math.abs((await middle(answers)) - (await middle(worked)))
    )
    .toBeLessThanOrEqual(3)
  await answers.click()
  await card.getByRole("button", { name: "Don't reply" }).click()
  await leaveSidebar(page)
  await pictures(window, "next-arc")
  // Its steps open under the line, what it did first, and come into view
  // with it, at the chat's end too.
  await sized(window, 1440, 480)
  await worked.scrollIntoViewIfNeeded()
  await worked.click()
  await expect(worked).toHaveAttribute("aria-expanded", "true")
  const steps = card.getByText(/^(Ran|Edited|Read).*edited|^Edited/i).first()
  await expect(steps).toBeInViewport({ ratio: 1 })
  await expect(worked).toBeInViewport({ ratio: 1 })
  await pictures(window, "next-arc-open")
})

test("an Arc's message box is one row at every width: all it runs with and what it hears are under its ⋯, reached and left by keys, and it grows with the text (#5597)", async () => {
  window = await startWindow({
    // In the box, whose look this holds (#5707).
    files: { "config/agents.toml": 'message-box = "in"\n' },
  })
  const { page } = window
  await addWork(window)
  await send(window, "steps lead")
  call(window, "agents.make_arc", {
    task: threadNamed(window, "steps lead")!.id,
    arc: true,
  })
  const card = page.locator("[data-next-card]")
  await sidebarOf(page).locator("[data-arc]").click()
  await leaveSidebar(page)
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  const row = box.locator("xpath=ancestor::form[1]")
  const more = card.getByRole("button", { name: "Mode, account and model" })
  const button = (name: string) =>
    card.getByRole("button", { name, exact: true })
  const middle = async (at: Locator) => {
    const { y, height } = (await at.boundingBox())!
    return y + height / 2
  }
  for (const width of [1440, 728, 390]) {
    await page.setViewportSize({ width, height: 900 })
    await expect(more).toBeVisible()
    await expect(card.getByRole("button", { name: /^Model: / })).toHaveCount(0)
    const line = await middle(box)
    for (const one of [button("Add files"), more, button("Send")])
      expect(Math.abs((await middle(one)) - line)).toBeLessThanOrEqual(1)
  }
  await page.setViewportSize({ width: 1440, height: 900 })

  // By keys: ⋯ opens, says what it is, and Esc gives the focus back.
  await more.focus()
  await page.keyboard.press("Enter")
  const about = page.getByLabel("About this Arc")
  await expect(about).toContainText("Context26% used")
  await expect(about).toContainText("Spent$0.25 this session")
  await expect(about).toContainText("Works inWork")
  await expect(about).toContainText("HearsEvery Project")
  await expect(page.getByRole("button", { name: /^Model: / })).toBeVisible()
  await pictures(window, "next-arc-more")
  await page.keyboard.press("Escape")
  await expect(about).toBeHidden()
  await expect(more).toBeFocused()

  // More lines grow it, and its buttons stay at the last one.
  const low = (await row.boundingBox())!.height
  await box.fill("one")
  await box.press("Shift+Enter")
  await box.pressSequentially("two")
  await expect
    .poll(async () => (await row.boundingBox())!.height)
    .toBeGreaterThan(low)
  expect(await middle(button("Send"))).toBeGreaterThan(await middle(box))
  await pictures(window, "next-arc-lines")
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
