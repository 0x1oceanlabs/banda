import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  draftTask,
  headerShows,
  openNew,
  read,
  startWindow,
  type Window,
  terminalTile,
  running,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** Moves the New Thread in `scope` from the Project `from` to the one
 * whose name starts with `to`, by its picker. */
async function pickProject(scope: Locator, from: string, to: string) {
  await scope.getByRole("button", { name: `Project: ${from}` }).click()
  await scope
    .page()
    .getByRole("menu")
    .getByRole("menuitemradio", { name: new RegExp(`^${to}`) })
    .first()
    .click()
}

test("Alt+` drops the drawer: a Task over the card that stays as it was, and its pin puts it in the card", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const mine = page
    .getByRole("region", { name: "hello" })
    .getByRole("textbox", { name: "Message to Fake AI" })

  const drawer = page.getByRole("dialog", { name: "Drawer" })
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  const ask = drawer.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(ask).toBeFocused()
  await ask.fill("quick one")
  await ask.press("Enter")
  await expect(drawer.getByText("You said: quick one")).toBeVisible()
  // Its header is a Thread's, as in the card: Threads' Mark in the icon's
  // place, its title, which opens the Thread menu, and its Project's sign.
  await expect
    .poll(() => headerShows(drawer))
    .toEqual(["mark", "quick one", "project", "buttons"])
  await expect(
    drawer
      .locator("header")
      .first()
      .getByRole("button", { name: "quick one", exact: true })
  ).toHaveAttribute("aria-haspopup", "menu")
  await page.screenshot({ path: "test-results/8b-drawer.png" })

  // Esc lifts it, and the focus goes back to the card.
  await page.keyboard.press("Escape")
  await expect(drawer).not.toHaveAttribute("data-drawer")
  await expect(mine).toBeFocused()
  // Dropped again, it is as it was.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await expect(drawer.getByText("You said: quick one")).toBeVisible()
  // The key lifts it too.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).not.toHaveAttribute("data-drawer")

  // Its pin puts it in the card; the next drop is a new Thread.
  await page.keyboard.press("Alt+Backquote")
  await drawer.getByRole("button", { name: "Pin" }).click()
  await expect(drawer).toBeHidden()
  const pinned = page.getByRole("region", { name: "quick one" })
  await expect(pinned.getByText("You said: quick one")).toBeVisible()
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await expect(drawer.getByText("You said: quick one")).toBeHidden()
})

test("the drawer's New Thread changes Project in the drawer, and the card under it stays as it was, its terminal running", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  const brand = join(dir, "root", "Brand")
  mkdirSync(brand)
  window.banda("project", "add", brand)
  await openNew(page, "Terminal")
  const terminal = terminalTile(page)
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("echo $$ > shell.pid")
  await page.keyboard.press("Enter")
  const pid = join(dir, "root", "Work", "shell.pid")
  await expect.poll(() => read(pid)).toMatch(/^\d+\n$/)
  const shell = Number(read(pid))
  await expect(terminal).toHaveAttribute("data-focused", "true")
  const drawer = page.getByRole("dialog", { name: "Drawer" })
  // Lifted, the card is as it was, its terminal in focus and running.
  const unchanged = async () => {
    await page.keyboard.press("Alt+Backquote")
    await expect(drawer).not.toHaveAttribute("data-drawer")
    await expect(terminal).toHaveAttribute("data-focused", "true")
    await expect(screen).toHaveAttribute("data-state", "running")
    expect(running(shell)).toBe(true)
  }

  // Another Project, picked in the drawer: its draft, in home, which is
  // Work as the first Project made, is Brand's now, in the drawer.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await pickProject(drawer, "Work", "Brand")
  await expect(
    drawer.getByRole("button", { name: "Project: Brand" })
  ).toBeVisible()
  await unchanged()

  // No Project, and its first message, which makes its scratch Project:
  // the Thread stays in the drawer, and the drawer, lifted as it was
  // sent, stays lifted as the Thread comes.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await pickProject(drawer, "Brand", "No Project")
  const ask = drawer.getByRole("textbox", { name: "Message to Fake AI" })
  await ask.fill("quick one")
  await ask.press("Enter")
  await unchanged()
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await expect(drawer.getByText("You said: quick one")).toBeVisible()
  await unchanged()
})
