/**
 * What a new Task's message carries goes along when its Project changes
 * before the first message: a picture stays in the draft and is sent, and
 * a file dropped is named where the Task can read it (#5772).
 */
import { mkdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { addWork, nextCard, startsIn, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** A new Task in Work, with another Project, "Home", to change to. */
async function draftOfWork(page: Page) {
  await addWork(window)
  const folder = join(window.dir, "Home")
  mkdirSync(folder)
  await window.asWindow("projects.add", { folder, name: "Home" })
  await page.keyboard.press("Alt+Enter")
  const draft = nextCard(page).getByRole("region", { name: "New", exact: true })
  await expect(draft.getByRole("textbox")).toBeFocused()
  const to = async (name: string) => {
    await startsIn(draft, { name })
    await expect(
      draft.getByRole("button", { name: `Project: ${name}` })
    ).toBeVisible()
  }
  await to("Work")
  return { draft, to }
}

test("a picture in a new Task's message stays as its Project changes, and is sent", async () => {
  window = await startWindow()
  const { page } = window
  const { draft, to } = await draftOfWork(page)
  const buffer = await page.screenshot()
  await draft
    .locator('input[type="file"]')
    .setInputFiles({ name: "shot.png", mimeType: "image/png", buffer })
  const picture = nextCard(page).getByRole("button", {
    name: "Quick Look shot.png",
  })
  await expect(picture).toBeVisible()
  await to("Home")
  // What reads it there has answered by now.
  await page.waitForTimeout(1000)
  await expect(picture).toBeVisible()
  await draft.getByRole("textbox").fill("Look at this")
  await draft.getByRole("textbox").press("Enter")
  await expect(
    nextCard(page)
      .getByRole("log")
      .getByRole("button", { name: "Quick Look shot.png" })
  ).toBeVisible()
})

test("a file dropped on a new Task is named in the data of the Project it changes to", async () => {
  window = await startWindow()
  const { page } = window
  const { draft, to } = await draftOfWork(page)
  await draft.locator('input[type="file"]').setInputFiles({
    name: "notes.md",
    mimeType: "text/markdown",
    buffer: Buffer.from("# notes"),
  })
  const chip = nextCard(page).locator("[data-chip=file]")
  await expect(chip).toHaveText(["notes.md"])
  const was = (await chip.getAttribute("title"))!
  await to("Home")
  await expect(chip).toHaveText(["notes.md"])
  const projects = JSON.parse(window.banda("call", "projects.list")).ok
  const home = projects.find(({ name }: { name: string }) => name === "Home")
  await expect(chip).toHaveAttribute("title", new RegExp(`/${home.id}/files/`))
  const now = (await chip.getAttribute("title"))!
  expect(now).not.toBe(was)
  expect(readFileSync(now, "utf8")).toBe("# notes")
})

test("a new Task's picture and file go along to No Project and back out of it", async () => {
  window = await startWindow()
  const { page } = window
  const { draft, to } = await draftOfWork(page)
  const input = draft.locator('input[type="file"]')
  await input.setInputFiles({
    name: "shot.png",
    mimeType: "image/png",
    buffer: await page.screenshot(),
  })
  await input.setInputFiles({
    name: "notes.md",
    mimeType: "text/markdown",
    buffer: Buffer.from("# notes"),
  })
  const picture = draft.getByRole("button", { name: "Quick Look shot.png" })
  const chip = draft.locator("[data-chip=file]")
  await expect(chip).toHaveText(["notes.md"])
  const kept = async () => {
    // What reads the picture there has answered by now.
    await page.waitForTimeout(1000)
    await expect(picture).toBeVisible()
    await expect(chip).toHaveText(["notes.md"])
    const at = (await chip.getAttribute("title"))!
    expect(readFileSync(at, "utf8")).toBe("# notes")
    return at
  }
  const work = await kept()
  await to("No Project")
  const none = await kept()
  expect(none).not.toBe(work)
  await to("Home")
  const home = await kept()
  expect(home).not.toBe(none)
  const { ok } = JSON.parse(window.banda("call", "projects.list"))
  const { id } = ok.find(({ name }: { name: string }) => name === "Home")
  expect(home).toContain(`/${id}/files/`)
})

test("in a window of its own too, a new Task's picture and words go along as its Project changes", async () => {
  window = await startWindow()
  const { page, app } = window
  const { draft } = await draftOfWork(page)
  const buffer = await page.screenshot()
  await draft
    .locator('input[type="file"]')
    .setInputFiles({ name: "shot.png", mimeType: "image/png", buffer })
  // Kept, so the draft has it in any window.
  await expect(draft.getByRole("button", { name: "Send" })).toBeEnabled()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  const alone = popped.getByRole("region", { name: "New", exact: true })
  await expect(
    alone.getByRole("button", { name: "Quick Look shot.png" })
  ).toBeVisible()
  await alone.getByRole("textbox").fill("Look at this")
  await startsIn(alone, { name: "Home" })
  // It is another Pane there, which the window shows.
  await expect(
    draft.getByRole("button", { name: "Project: Home" })
  ).toBeVisible()
  await expect(
    draft.getByRole("button", { name: "Quick Look shot.png" })
  ).toBeVisible()
  await expect(draft.getByRole("textbox")).toHaveText("Look at this")
  await expect(draft.getByRole("button", { name: "Send" })).toBeEnabled()
})
