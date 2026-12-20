import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  newTerminal,
  read as readFile,
  startWindow,
  type Window,
  atDoor,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a terminal's right click copies, pastes, selects all, clears and acts on a link", async () => {
  window = await startWindow({ old: true })
  const { page, dir } = window
  const project = join(dir, "root", "Work")
  const read = (name: string) => readFile(join(project, name))
  const clipboard = () => window.clipboard.text()
  const screen = await newTerminal(page)
  writeFileSync(join(project, "notes.txt"), "Notes\n")
  await screen.click()
  // The path on the first row, then the prompt.
  await page.keyboard.type("clear; printf './notes.txt\\n'; : > printed")
  await page.keyboard.press("Enter")
  await expect.poll(() => read("printed")).toBe("")
  const canvas = screen.locator("canvas").first()
  const box = (await canvas.boundingBox())!
  const menu = page.getByRole("menu", { name: "Terminal" })
  const item = (name: string) => menu.getByRole("menuitem", { name })
  // Its name ends with its key.
  const copy = menu.getByRole("menuitem", { name: /^Copy\s*(Ctrl|⌘)/ })

  // On the path: what a link does, and copy, which waits for a selection.
  await canvas.click({ button: "right", position: { x: 24, y: 8 } })
  await expect(item("Open in Banda")).toBeVisible()
  // A tab at a door opens nothing on the machine's own desktop.
  if (atDoor()) await expect(item("Open in its app")).toHaveCount(0)
  else await expect(item("Open in its app")).toBeVisible()
  await expect(copy).toBeDisabled()
  await page.screenshot({ path: "test-results/terminal-menu.png" })
  await item("Copy path").click()
  await expect(menu).toBeHidden()
  await expect.poll(clipboard).toBe(join(project, "notes.txt"))

  // Away from it: no link; Select all then Copy takes the screen's text.
  const below = { x: box.width / 2, y: box.height - 20 }
  await canvas.click({ button: "right", position: below })
  await expect(item("Copy path")).toHaveCount(0)
  await item("Select all").click()
  await canvas.click({ button: "right", position: below })
  await copy.click()
  await expect.poll(clipboard).toContain("./notes.txt")

  // Paste types the clipboard to the program, and Clear types Ctrl+L, as
  // it hears them; the focus is back on the screen.
  await page.keyboard.type("cat > typed.txt")
  await page.keyboard.press("Enter")
  await canvas.click({ button: "right", position: below })
  const paste = menu.getByRole("menuitem", { name: /^Paste/ })
  if (atDoor()) {
    // A tab pastes by its own keys alone (ADR 0063, decision 3): its menu
    // shows them, and the words are typed here.
    await expect(paste).toBeDisabled()
    await page.keyboard.press("Escape")
    await page.keyboard.type("pasted\n")
  } else {
    await window.clipboard.write("pasted\n")
    await paste.click()
  }
  await expect.poll(() => read("typed.txt")).toBe("pasted\n")
  await canvas.click({ button: "right", position: below })
  await menu.getByRole("menuitem", { name: /^Clear/ }).click()
  await page.keyboard.press("Enter")
  await expect.poll(() => read("typed.txt")).toBe("pasted\n\f\n")
  await page.keyboard.press("Control+d")

  // A program that takes the mouse hears the right click; with Shift the
  // menu opens all the same.
  await page.keyboard.type("printf '\\033[?1000h'; : > tracking")
  await page.keyboard.press("Enter")
  await expect.poll(() => read("tracking")).toBe("")
  // The file says the shell ran the line, not that the screen read it: a
  // right click before then opens the menu, which closes again (#2397).
  await expect
    .poll(async () => {
      await canvas.click({ button: "right", position: below })
      const opened = await menu.isVisible()
      if (opened) {
        // An Escape before the menu takes the keys is the screen's (#3332).
        await expect(menu).toBeFocused()
        await page.keyboard.press("Escape")
      }
      await expect(menu).toBeHidden()
      return opened
    })
    .toBe(false)
  await canvas.click({ button: "right", position: below, modifiers: ["Shift"] })
  // It takes the keys a moment after it shows: an Escape before then is
  // the screen's.
  await expect(menu).toBeFocused()
  // Escape gives the screen its focus back.
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  await expect(
    page.getByRole("textbox", { name: "Terminal input" })
  ).toBeFocused()
})

test("Ctrl with + − 0 zooms a terminal, and the shell hears its new size", async () => {
  window = await startWindow({ old: true })
  const { page, dir } = window
  const project = join(dir, "root", "Work")
  const screen = await newTerminal(page)
  await screen.click()
  // The columns the shell has, once its size settled: the badge is gone.
  const badge = page.getByRole("status", { name: "Zoom" })
  let asked = 0
  const cols = async () => {
    await expect(badge).toBeHidden()
    const file = join(project, `cols-${++asked}.txt`)
    await page.keyboard.type(`tput cols > ${file}`)
    await page.keyboard.press("Enter")
    await expect.poll(() => readFile(file)).toMatch(/^\d+\n$/)
    return Number(readFile(file))
  }
  const before = await cols()
  await page.keyboard.press("Control+Equal")
  await page.keyboard.press("Control+Equal")
  await expect(badge).toHaveText("125%")
  await page.screenshot({ path: "test-results/terminal-zoom.png" })
  expect(await cols()).toBeLessThan(before)
  await page.keyboard.press("Control+Minus")
  await expect(badge).toHaveText("110%")
  await page.keyboard.press("Control+Digit0")
  await expect(badge).toHaveText("100%")
  expect(await cols()).toBe(before)
})

test("Ctrl+Shift+F finds in a terminal's scrollback, steps from the newest, and Escape gives the keys back (#1833)", async () => {
  window = await startWindow({ old: true })
  const { page, dir } = window
  const project = join(dir, "root", "Work")
  const screen = await newTerminal(page)
  await screen.click()
  // More rows than it shows, so the first is in its scrollback.
  await page.keyboard.type(
    // The words are whole only in what it prints, not in the line typed.
    "for n in $(seq 1 80); do echo row $n; done; echo '✅ 漢 nee''dle-top'; : > printed"
  )
  await page.keyboard.press("Enter")
  await expect.poll(() => readFile(join(project, "printed"))).toBe("")

  await page.keyboard.press("Control+Shift+F")
  const field = page.getByRole("textbox", { name: "Find in terminal" })
  await expect(field).toBeFocused()
  await field.fill("ROW 7")
  // row 7 and row 70 to 79, the newest first.
  await expect(page.getByText("11 of 11", { exact: true })).toBeVisible()
  await page.screenshot({ path: "test-results/terminal-find.png" })
  await field.press("Enter")
  await expect(page.getByText("1 of 11", { exact: true })).toBeVisible()
  await field.press("Shift+Enter")
  await expect(page.getByText("11 of 11", { exact: true })).toBeVisible()
  // An emoji and a wide letter before the words: the selection is on them.
  await field.fill("needle")
  await expect(page.getByText("1 of 1", { exact: true })).toBeVisible()
  await field.fill("nothing like it")
  await expect(page.getByText("No results", { exact: true })).toBeVisible()

  // Escape closes it, and what is typed goes to the shell again.
  await field.press("Escape")
  await expect(field).toHaveCount(0)
  await page.keyboard.type(": > after-find")
  await page.keyboard.press("Enter")
  await expect.poll(() => readFile(join(project, "after-find"))).toBe("")
})
