/**
 * What a new Task's message carries goes along when its Project changes
 * before the first message: a picture stays in the draft and is sent, and
 * a file dropped is named where the Task can read it (#5772).
 */
import { mkdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { addWork, nextCard, startWindow, type Window } from "./window"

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
  const draft = nextCard(page).getByRole("region", { name: "New Task" })
  await expect(draft.getByRole("textbox")).toBeFocused()
  const to = async (name: string) => {
    await draft.getByRole("button", { name: /^Project: / }).click()
    await page
      .getByRole("menuitemradio", { name: new RegExp(`^${name}`) })
      .click()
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
