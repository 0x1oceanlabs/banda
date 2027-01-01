/**
 * New is one page (ADR 0231, #5770): its switch between a Task and an Arc
 * changes that alone; its message box stands still as what is over and
 * under it changes, and says in its row where it starts, giving way in one
 * order as it narrows; and it goes to the foot as the first message is
 * sent. Its pictures are `next-new-*.png`.
 */
import { execFileSync } from "node:child_process"
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  addWork,
  draftTask,
  footWhole,
  leaveSidebar,
  nextCard,
  pictures,
  send,
  sidebarOf,
  startsIn,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

const boxOf = (draft: Locator) => draft.locator("[data-slot=composer-box]")

test("the switch changes a Task to an Arc and back, and nothing else: the words, the caret, a file and the Project stay, and the box does not move", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const kind = (name: string) => thread.getByRole("radio", { name })
  const top = async () => (await boxOf(thread).boundingBox())!.y
  await expect(kind("Task")).toBeChecked()
  await expect(composer).toHaveAttribute(
    "aria-placeholder",
    "What do you need?"
  )
  const buffer = await page.screenshot()
  const stood = await top()

  await page.keyboard.type("one three")
  for (let i = 0; i < 6; i++) await page.keyboard.press("ArrowLeft")
  await kind("Arc").click()
  await expect(kind("Arc")).toBeChecked()
  await expect(
    thread.getByRole("button", { name: "Hears: Work" })
  ).toBeVisible()
  await page.keyboard.type(" two")
  await expect(composer).toHaveText("one two three")
  expect(await top()).toBe(stood)
  await leaveSidebar(page)
  await pictures(window, "next-new-arc")

  // More words grow it down.
  const sized = await top()
  await composer.press("Control+End")
  // The editor hears where the caret went with the next frame, no sooner.
  await page.evaluate(
    () => new Promise((heard) => requestAnimationFrame(() => setTimeout(heard)))
  )
  for (const words of ["four", "five"]) {
    await page.keyboard.press("Shift+Enter")
    await page.keyboard.type(words)
  }
  expect(await top()).toBe(sized)
  await thread
    .locator('input[type="file"]')
    .setInputFiles({ name: "shot.png", mimeType: "image/png", buffer })
  const picture = nextCard(page).getByRole("button", {
    name: "Quick Look shot.png",
  })
  await expect(picture).toBeVisible()
  await kind("Task").click()
  await expect(
    thread.getByRole("button", { name: "Project: Work" })
  ).toBeVisible()
  await expect(picture).toBeVisible()
  await expect(composer).toContainText("one two three")
  await pictures(window, "next-new-task")
})

test("its row says the Project and the copy it works in, and gives way as it narrows: nothing is cut but the Project's name", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const folder = join(window.dir, "root", "Work")
  mkdirSync(folder, { recursive: true })
  const git = (...args: string[]) => execFileSync("git", args, { cwd: folder })
  git("init", "-q")
  git(
    "-c",
    "user.name=a",
    "-c",
    "user.email=a@example.com",
    "commit",
    "-q",
    "--allow-empty",
    "-m",
    "one"
  )
  // An Agent says its models with its first turn.
  await send(window, "hello")
  const { thread } = await draftTask(window)
  const project = thread.getByRole("button", { name: "Project: Work" })
  await project.click()
  await page.getByRole("menuitem", { name: /^Works in/ }).click()
  await page.getByRole("menuitemradio", { name: /^A copy of its own/ }).click()
  const copy = project.locator("[data-copy]")
  await expect(copy).toHaveText("copy")
  await leaveSidebar(page)
  await pictures(window, "next-new-copy")

  const effort = thread.getByRole("button", { name: /^Model: / })
  for (const [width, copied, medium] of [
    [728, true, true],
    [390, false, false],
  ] as const) {
    await page.setViewportSize({ width, height: 844 })
    await expect(copy.getByText("copy")).toBeVisible({ visible: copied })
    await expect(copy).toBeVisible()
    await expect(effort.getByText("Medium")).toBeVisible({ visible: medium })
    await expect(project.getByText("Work")).toBeVisible()
    await footWhole(thread)
  }
  // In none it is said whole, or by its sign alone.
  await startsIn(page.locator("[data-draft]"), { name: "No Project" })
  const none = page.getByRole("button", { name: "Project: No Project" })
  await expect(none.getByText("No Project")).toBeVisible()
  await footWhole(page.locator("[data-draft]"))
  await page.setViewportSize({ width: 300, height: 844 })
  await expect(none).toBeVisible()
  await expect(none.getByText("No Project")).toBeHidden()
  await footWhole(page.locator("[data-draft]"))
})

test("the model and the mode picked stay as its Project changes, and it starts with them (#5903)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  // An Agent says its models and its modes with its first turn.
  await send(window, "hello")
  await draftTask(window)
  const draft = page.locator("[data-draft]")
  const model = draft.getByRole("button", { name: /^Model: / })
  const mode = (name: string) =>
    draft.getByRole("button", { name: `Mode: ${name}` })
  await model.click()
  const models = page.getByRole("listbox", { name: "Model" })
  await models.getByRole("option", { name: /^Smart/ }).click()
  await page.keyboard.press("Escape")
  const picked = "Model: Smart, Medium"
  await expect(model).toHaveAccessibleName(picked)
  await draft.getByRole("button", { name: /^Mode: / }).click()
  await page.getByRole("menuitemradio", { name: /^Accept edits/ }).click()
  await expect(mode("Accept edits")).toBeVisible()

  for (const name of ["No Project", "Work"]) {
    await startsIn(draft, { name })
    await expect(
      draft.getByRole("button", { name: `Project: ${name}` })
    ).toBeVisible()
    await expect(model).toHaveAccessibleName(picked)
    await expect(mode("Accept edits")).toBeVisible()
  }
  const box = draft.getByRole("textbox", { name: /^Message to / })
  await box.fill("which settings")
  await box.press("Enter")
  await expect(
    page.locator("[data-next-card]").getByText(/^Mode acceptEdits, model /)
  ).toBeVisible()
})

test("sent, the box goes from the middle to the foot in one move", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  /** Whether the box is on its way. */
  const moving = () =>
    document
      .getAnimations()
      .some(
        ({ effect }) =>
          effect?.getTiming().duration === 320 &&
          !!(effect as KeyframeEffect).target?.matches(
            "[data-slot=composer-box]"
          )
      )
  const middle = (await boxOf(thread).boundingBox())!.y
  await composer.fill("hello")
  const seen = page.waitForFunction(moving)
  await composer.press("Enter")
  await seen
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect.poll(() => page.evaluate(moving)).toBe(false)
  expect((await boxOf(thread).boundingBox())!.y).toBeGreaterThan(middle + 100)
})

test("a menu goes as its Pane gives way to another, a new Task's and a started one's (#5794)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const menu = page.locator("[role=menu], [data-slot=popover-content]")
  const mode = page.getByRole("button", { name: /^Mode: / })
  // The Task's, then that of the New the first press opened.
  for (let press = 0; press < 2; press++) {
    await mode.filter({ visible: true }).click()
    await expect(menu.filter({ visible: true })).toHaveCount(1)
    await page.keyboard.press("Alt+KeyN")
    await expect(menu.filter({ visible: true })).toHaveCount(0)
    await expect(
      page
        .getByRole("region", { name: "New", exact: true })
        .filter({ visible: true })
        .getByRole("textbox")
    ).toBeFocused()
  }
})

test("one New with nothing in it at most, and no line for it; with words, a file or a Project chosen it has its line, and none is lost as New opens (#5795)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const sidebar = sidebarOf(page)
  const lines = sidebar.locator("[data-pane-row]")
  const drafts = page.locator("[data-draft]")
  const shown = nextCard(page)
    .getByRole("region", { name: "New", exact: true })
    .filter({ visible: true })
  const box = shown.getByRole("textbox")
  const opens = async () => {
    await page.keyboard.press("Alt+KeyN")
    await expect(box).toBeFocused()
    await expect(box).toHaveText("")
  }
  // However often it is pressed.
  for (let press = 0; press < 3; press++) await opens()
  await expect(drafts).toHaveCount(1)
  await expect(lines).toHaveCount(0)

  // One letter, and New at once.
  await page.keyboard.type("a")
  await page.keyboard.press("Alt+KeyN")
  await expect(lines).toHaveCount(1)
  await expect(drafts).toHaveCount(2)
  await expect(box).toBeFocused()

  await shown.locator('input[type="file"]').setInputFiles({
    name: "shot.png",
    mimeType: "image/png",
    buffer: await page.screenshot(),
  })
  const picture = page.getByRole("button", { name: "Quick Look shot.png" })
  await expect(picture).toBeVisible()
  await expect(lines).toHaveCount(2)
  await opens()

  await startsIn(shown, { name: "No Project" })
  await expect(
    shown.getByRole("button", { name: "Project: No Project" })
  ).toBeVisible()
  await expect(lines).toHaveCount(3)
  await opens()
  await expect(drafts).toHaveCount(4)
  await expect(lines).toHaveCount(3)

  // Each is where its line goes, with what it had.
  await lines.nth(0).click()
  await expect(box).toHaveText("a")
  await lines.nth(1).click()
  await expect(picture.filter({ visible: true })).toBeVisible()
  await lines.nth(2).click()
  await expect(
    shown.getByRole("button", { name: "Project: No Project" })
  ).toBeVisible()
  // And after a reload.
  await page.reload()
  await expect(lines).toHaveCount(3)
  await lines.nth(0).click()
  await expect(box).toHaveText("a")
})
