import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { pathToFileURL } from "node:url"
import { expect, test } from "@playwright/test"
import { atDoor, draftTask, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("Edited files opens the current file without Git and keeps Changes after deletion", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const notes = join(dir, "root", "Work", "notes.md")
  writeFileSync(notes, "original\n")
  await composer.fill("edit on disk")
  await composer.press("Enter")
  const card = thread.getByRole("region", { name: "Changed files" })
  const name = card.getByRole("button", { name: "Open notes.md" })
  await expect(name).toBeVisible()
  writeFileSync(notes, "# Edited later\n")
  await name.press("Enter")
  const file = page.getByRole("region", { name: "notes.md", exact: true })
  await expect(
    file.getByRole("heading", { name: "Edited later" })
  ).toBeVisible()
  await expect(page.getByRole("region", { name: "Diff" })).toHaveCount(0)

  rmSync(notes)
  await name.click()
  await expect(page.getByText(`No such file: ${notes}`)).toBeVisible()
  await card.getByRole("button", { name: /Changes in notes\.md/ }).click()
  const diff = page.getByRole("region", { name: "Diff" })
  await expect(diff.getByText("original", { exact: true })).toBeVisible()
  await expect(diff.getByText("Edited later")).toHaveCount(0)
})

test("a reply's paths link to their files, which a click opens and the menu acts on", async () => {
  window = await startWindow()
  const { page, dir } = window
  const project = join(dir, "root", "Work")
  const notes = join(project, "docs", "notes.md")
  const code = join(project, "src", "app.js")
  // A tab at a door has no app, editor or folder of the machine's: its
  // paths open in Banda alone.
  const door = atDoor()
  // What the system would open, or show in its folder.
  if (!door)
    await window.app.evaluate(({ shell }) => {
      const done: string[] = []
      ;(globalThis as { outside?: string[] }).outside = done
      shell.openPath = async (path) => {
        done.push(`open ${path}`)
        return ""
      }
      shell.showItemInFolder = (path) => {
        done.push(`show ${path}`)
      }
    })
  const outside = () =>
    window.app.evaluate(() => (globalThis as { outside?: string[] }).outside)

  const { thread, composer } = await draftTask(window)
  // In the Project it made.
  mkdirSync(join(project, "docs"))
  mkdirSync(join(project, "src"))
  writeFileSync(notes, "one\ntwo\nthree\n")
  writeFileSync(code, "export {}\n")
  writeFileSync(join(project, "docs", "My notes.md"), "spaced\n")
  await composer.fill(
    `See \`docs/notes.md:3\` and \`docs/gone.md\`, also src/app.js in prose, [the notes](docs/notes.md#L2), [spaced](<docs/My notes.md>) and [by URL](${pathToFileURL(code).href}).`
  )
  await composer.press("Enter")
  const reply = thread.locator("[data-quotable]")
  const chip = reply.locator("a[data-file][data-kind=code]")
  await expect(chip).toHaveText("docs/notes.md:3")
  await expect(chip).toHaveAttribute("data-file", notes)
  await expect(chip).toHaveAttribute(
    "title",
    door
      ? `${notes}:3\nClick to open in Banda`
      : `${notes}:3\nClick to open in Banda · Ctrl+click to open in its app`
  )
  await expect(chip.locator("[data-folder]")).toHaveText("docs/")
  // No file there: code as it was.
  await expect(reply.getByText("docs/gone.md")).toBeVisible()
  await expect(reply.locator("a[data-file]")).toHaveCount(5)
  await expect(reply.locator("a[data-file][data-kind=text]")).toHaveText(
    "src/app.js"
  )
  await expect(reply.locator("a[data-file][data-kind=named]")).toHaveText([
    "the notes(notes.md)",
    "spaced(My notes.md)",
    "by URL(app.js)",
  ])
  await page.screenshot({ path: "test-results/thread-paths.png" })

  // Ctrl+click: in its app, or at a door in Files as a click; a click: in
  // Files (ADR 0073, decision 12).
  await chip.click({ modifiers: ["Control"] })
  if (door)
    await expect(
      page.getByRole("region", { name: "notes.md", exact: true })
    ).toBeVisible()
  else await expect.poll(outside).toEqual([`open ${notes}`])
  await reply.locator("a[data-file][data-kind=text]").click()
  // The Files Pane by its name alone: the Thread's, its first message,
  // names app.js too.
  await expect(
    page.getByRole("region", { name: "app.js", exact: true })
  ).toBeVisible()

  // Its menu: open, Quick Look, show, copy either path, name it in the
  // message.
  const menu = page.getByRole("menu", { name: "Task" })
  await chip.click({ button: "right" })
  await expect(menu.getByRole("menuitem")).toHaveText([
    "Open in Banda",
    "Quick Look",
    ...(door ? [] : [/^Open in its app/, "Show in folder"]),
    "Copy full path",
    "Copy relative path",
    "Add to message",
  ])
  // Quick Look shows it over the desk, and Esc closes it (ADR 0073,
  // decision 12).
  await menu.getByRole("menuitem", { name: "Quick Look" }).click()
  const peek = page.locator("[data-peek]")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: notes.md")
  await page.keyboard.press("Escape")
  await expect(peek).toBeHidden()
  await chip.click({ button: "right" })
  await menu.getByRole("menuitem", { name: "Copy relative path" }).click()
  await expect.poll(() => window.clipboard.text()).toBe("docs/notes.md:3")
  await expect(menu).toBeHidden()
  if (!door) {
    await chip.click({ button: "right" })
    await menu.getByRole("menuitem", { name: "Show in folder" }).click()
    await expect.poll(outside).toEqual([`open ${notes}`, `show ${notes}`])
    await expect(menu).toBeHidden()
  }
  await chip.click({ button: "right" })
  await menu.getByRole("menuitem", { name: "Add to message" }).click()
  await expect(composer).toContainText("notes.md")

  // A file gone since says so.
  rmSync(notes)
  await chip.click()
  await expect(page.getByText(`No such file: ${notes}`)).toBeVisible()
})
