import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import {
  addWork,
  besideTab,
  cardTab,
  nextCard,
  openBeside,
  pictures,
  scratchTask,
  draftTask,
  lineOf,
  openNew,
  startWindow,
  type Window,
  openWork,
  terminalTile,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("No Project creates a folder only on the first message", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await scratchTask(window)
  expect(existsSync(join(dir, "root", "scratch"))).toBe(false)
  await composer.fill("scratch hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: scratch hello")).toBeVisible()
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toContainText("scratch hello")
  expect(existsSync(join(dir, "root", "scratch"))).toBe(true)
  // Its line says it is of no Project.
  await expect(
    lineOf(page, "scratch hello").getByTitle("No Project")
  ).toBeVisible()
})

test("a No Project Thread starts in the mode the engine gives its Harness there, not the Pane's, where no Project read it (ADR 0083)", async () => {
  // Other AI's new Threads start Auto, as agents.toml says. A No Project
  // draft shows its mode as another Project reads it, and none where
  // there is none, as here: the engine gives it.
  window = await startWindow({
    other: true,
    files: { "config/agents.toml": '[start.other]\nmode = "auto"\n' },
  })
  const { page } = window
  // With no Project the window opens Arc's first Task: closed, a New Task
  // is of none.
  await expect(page.getByRole("region", { name: "Arc" })).toBeVisible()
  window.banda("act", "pane.close")
  await expect(page.getByRole("region", { name: "Arc" })).toBeHidden()
  await page.keyboard.press("Alt+Enter")
  const draft = page.getByRole("region", { name: "New Task" })
  await expect(
    draft.getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeVisible()
  await expect(draft.getByRole("button", { name: /^Mode:/ })).toHaveCount(0)
  await draft.getByRole("button", { name: "Account: Fake AI" }).click()
  await page.getByRole("button", { name: /^Other AI/ }).click()
  const toOther = draft.getByRole("textbox", { name: "Message to Other AI" })
  await toOther.fill("which settings")
  await toOther.press("Enter")
  await expect(page.getByText(/^Mode auto, model fast/)).toBeVisible()
  await expect(page.getByRole("button", { name: "Mode: Auto" })).toBeVisible()
})

test("a mode picked in a No Project draft is the one its Thread starts in", async () => {
  window = await startWindow()
  const { page } = window
  // Its mode shows as Work reads it, once there is a Work.
  await draftTask(window)
  const draft = page.getByRole("region", { name: "New Task" })
  await draft.getByRole("button", { name: "Project: Work" }).click()
  await page
    .getByRole("menu")
    .getByRole("menuitemradio", { name: /^No Project/ })
    .first()
    .click()
  await expect(
    draft.getByRole("button", { name: "Project: No Project" })
  ).toBeVisible()
  const composer = draft.getByRole("textbox", { name: "Message to Fake AI" })
  await draft.getByRole("button", { name: "Mode: Supervised" }).click()
  await page.getByRole("menuitemradio", { name: /^Auto(?!-accept)/ }).click()
  await expect(draft.getByRole("button", { name: "Mode: Auto" })).toBeVisible()
  await composer.fill("which settings")
  await composer.press("Enter")
  await expect(page.getByText(/^Mode auto, model fast/)).toBeVisible()
})

test("No Project keeps its first attachment and message in one folder", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await scratchTask(window)
  const shot = await page.screenshot()
  await thread
    .locator('input[type="file"]')
    .setInputFiles({ name: "shot.png", mimeType: "image/png", buffer: shot })
  await expect.poll(() => existsSync(join(dir, "root", "scratch"))).toBe(true)
  await composer.fill("image from scratch")
  // Send waits for the image's upload to end; Enter before it sends
  // nothing (#3429).
  await expect(
    page
      .getByRole("region", { name: "New Task" })
      .getByRole("button", { name: "Send" })
  ).toBeEnabled()
  await composer.press("Enter")
  await openWork(page.getByRole("region", { name: "image from scratch" }))
  await expect(page.getByText("I see 1 image: image/png.")).toBeVisible()
  expect(readdirSync(join(dir, "root", "scratch"))).toHaveLength(1)
})

/** Makes the Project "Promoted" from the Task "promote this". */
async function promoted(page: Page) {
  await lineOf(page, "promote this").click({ button: "right" })
  await page.getByRole("menuitem", { name: "Make a Project from it…" }).click()
  const dialog = page.getByRole("dialog", {
    name: "Make a Project from this Task",
  })
  await dialog.getByLabel("Name", { exact: true }).fill("Promoted")
  await dialog
    .getByRole("button", { name: "Make Project", exact: true })
    .click()
  await expect(dialog).toBeHidden()
}

test("a No Project Thread becomes a Project and keeps working after its folder moves", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer: first } = await scratchTask(window)
  await first.fill("promote this")
  await first.press("Enter")
  const thread = page.getByRole("region", { name: "promote this", exact: true })
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(
    thread.getByRole("button", { name: /^Worked for/ })
  ).toBeVisible()
  const scratch = join(dir, "root", "scratch")
  const original = join(scratch, readdirSync(scratch)[0])
  writeFileSync(join(original, "notes.txt"), "keep my files")
  await promoted(page)
  expect(existsSync(original)).toBe(false)
  expect(readFileSync(join(dir, "root", "Promoted", "notes.txt"), "utf8")).toBe(
    "keep my files"
  )
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toContainText("promote this")
  await composer.fill("after moving")
  await composer.press("Enter")
  await expect(thread.getByText("You said: after moving")).toBeVisible()
})

test("a file and Files open beside a No Project Task stay as its folder moves with its Project (#5466)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await addWork(window)
  const { composer } = await scratchTask(window)
  await composer.fill("promote this")
  await composer.press("Enter")
  await expect(page.getByRole("button", { name: /^Worked for/ })).toBeVisible()
  const scratch = join(dir, "root", "scratch")
  const original = join(scratch, readdirSync(scratch)[0]!)
  writeFileSync(join(original, "notes.txt"), "keep my files")
  await openBeside(page, "Files")
  const row = nextCard(page).getByRole("treeitem", { name: "notes.txt" })
  await row.dblclick()
  const notes = nextCard(page).getByRole("region", { name: "notes.txt" })
  await expect(notes).toContainText("keep my files")

  await promoted(page)
  expect(existsSync(original)).toBe(false)
  // It follows the file where it is now, and a page drawn anew finds it.
  const moved = join(dir, "root", "Promoted")
  writeFileSync(join(moved, "notes.txt"), "written after the move")
  await expect(notes).toContainText("written after the move")
  await page.reload()
  await expect(notes).toContainText("written after the move")
  writeFileSync(join(moved, "later.txt"), "new")
  // Files is named by the folder it is in now.
  await besideTab(page, "Promoted")
  await expect(row).toBeVisible()
  await expect(
    nextCard(page).getByRole("treeitem", { name: "later.txt" })
  ).toBeVisible()
  // The file opened again is the Pane there already.
  await row.dblclick()
  await expect(notes).toBeVisible()
  await expect(cardTab(page, "notes.txt")).toHaveCount(1)
  await pictures(window, "folder-moved", [1440])
})

test("promotion can keep the folder where it is", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await scratchTask(window)
  await composer.fill("keep here")
  await composer.press("Enter")
  await expect(page.getByRole("button", { name: /^Worked for/ })).toBeVisible()
  const scratch = join(dir, "root", "scratch")
  const original = join(scratch, readdirSync(scratch)[0])
  await page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /keep here/ })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: "Make a Project from it…" }).click()
  const dialog = page.getByRole("dialog", {
    name: "Make a Project from this Task",
  })
  await dialog.getByLabel("Name", { exact: true }).fill("Kept")
  await dialog.getByRole("radio", { name: /Keep it where it is/ }).check()
  await dialog
    .getByRole("button", { name: "Make Project", exact: true })
    .click()
  await expect(dialog).toBeHidden()
  expect(existsSync(original)).toBe(true)
  expect(existsSync(join(dir, "root", "Kept"))).toBe(false)
})

test("moving a No Project folder waits for its Turn and terminals", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await scratchTask(window)
  await composer.fill("please ask first")
  await composer.press("Enter")
  const thread = page.getByRole("region", {
    name: "please ask first",
    exact: true,
  })
  const question = thread.getByRole("group", { name: "Run a check" })
  await expect(question).toBeVisible()
  const row = page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /please ask first/ })
  const dialog = page.getByRole("dialog", {
    name: "Make a Project from this Task",
  })
  const openPromotion = async () => {
    await row.click({ button: "right" })
    await page
      .getByRole("menuitem", { name: "Make a Project from it…" })
      .click()
    await dialog.getByLabel("Name", { exact: true }).fill("Later")
    await dialog
      .getByRole("button", { name: "Make Project", exact: true })
      .click()
  }
  await openPromotion()
  await expect(dialog.getByRole("alert")).toContainText("Turn")
  expect(existsSync(join(dir, "root", "Later"))).toBe(false)
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click()
  await question.getByRole("button", { name: "Allow", exact: true }).click()
  await expect(
    thread.getByRole("button", { name: /^Worked for/ })
  ).toBeVisible()
  await openNew(page, "Terminal")
  const terminal = terminalTile(page)
  await expect(
    terminal.getByRole("region", { name: "Terminal screen" })
  ).toHaveAttribute("data-state", "running")
  await openPromotion()
  await expect(dialog.getByRole("alert")).toContainText("terminals")
  expect(existsSync(join(dir, "root", "Later"))).toBe(false)
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click()
  await terminal.getByRole("button", { name: /^Close / }).click()
  await openPromotion()
  await expect(dialog).toBeHidden()
  expect(existsSync(join(dir, "root", "Later"))).toBe(true)
})
