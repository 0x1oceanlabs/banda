/**
 * Run in the desktop's window alone. Those that run at a door too are in
 * `terminal.spec.ts` (`AT_THE_DOOR`, playwright.config.ts).
 */
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  addWork,
  scratchTask,
  draftTask,
  nextCard,
  offered,
  openNew,
  read,
  startWindow,
  type Window,
  sidebarOf,
  terminalIn,
  terminalTile,
  running,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Person works in a terminal in the Project, and closing it stops the shell", async () => {
  window = await startWindow()
  const { page, dir } = window
  await terminalIn(window)

  const terminal = terminalTile(page)
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("echo $$ > shell.pid; printf 'é 😀' > typed.txt")
  await page.keyboard.press("Enter")
  const project = join(dir, "root", "Work")
  await expect.poll(() => read(join(project, "typed.txt"))).toBe("é 😀")
  await page.screenshot({ path: "test-results/7-terminal.png" })

  // Out of the card, as the Person goes to a New Task, and back from its
  // line: the same shell goes on.
  await page.keyboard.press("Alt+Enter")
  await expect(screen).toBeHidden()
  await sidebarOf(page)
    .getByRole("option", { name: /root\/Work/ })
    .click()
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("echo again >> typed.txt")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "typed.txt"))).toBe("é 😀again\n")

  // Ctrl+W is the shell's: it deletes a word. Alt+W closes the Pane.
  await page.keyboard.type("echo one > word.txt two")
  await page.keyboard.press("Control+w")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "word.txt"))).toBe("one\n")

  // Ctrl added to a key Banda takes hands the shell that key with Alt:
  // Ctrl+Alt+W is Alt+W, Escape and w. A key Banda leaves free is sent as
  // it was: Ctrl+Alt+B is Escape and Ctrl+B.
  // The keys wait for read: the shell drops what was typed ahead.
  await page.keyboard.type(
    `: > reading; IFS= read -r x; printf '%s' "$x" > alt.txt`
  )
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "reading"))).toBe("")
  await page.keyboard.press("Control+Alt+KeyW")
  await page.keyboard.press("Control+Alt+KeyB")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "alt.txt"))).toBe("\x1bw\x1b\x02")
  await expect(terminal).toBeVisible()

  // Its header says what runs in it, and where.
  const header = terminal.locator("header")
  await expect(header).toContainText("root/Work")
  await page.keyboard.type("cat")
  await page.keyboard.press("Enter")
  await expect(header.getByRole("heading")).toHaveText("cat")

  const shell = Number(read(join(project, "shell.pid")))
  await page.keyboard.press("Alt+KeyW")
  // What still runs in it is said first.
  // Each step a check of its own: once the Pane stood after Enter, and
  // nothing said at which (#5499).
  const ask = page.getByRole("dialog", { name: "Close this Pane?" })
  await expect(ask).toContainText("cat still runs. Closing ends it.")
  await expect(ask.getByRole("button", { name: /^Close/ })).toBeFocused()
  await page.keyboard.press("Enter")
  await expect(ask).toBeHidden()
  await expect(terminal).toBeHidden()
  await expect.poll(() => running(shell)).toBe(false)
})

test("with Ctrl+Alt the mod, Banda's keys hold it and Alt keys are the shell's (ADR 0068)", async () => {
  window = await startWindow({
    files: { "config/keys.toml": 'mod = "Ctrl+Alt"\n' },
  })
  const { page, dir } = window
  await addWork(window)
  await page.keyboard.press("Control+Alt+KeyN")
  await offered(page.locator("section[data-tile]"), "Terminal").click()
  const terminal = terminalTile(page)
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()

  // Alt+R is the shell's now, Escape and r, as the program asked for it.
  const space = join(dir, "root", "Work")
  await page.keyboard.type(
    `: > reading; IFS= read -r x; printf '%s' "$x" > alt.txt`
  )
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(space, "reading"))).toBe("")
  await page.keyboard.press("Alt+KeyR")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(space, "alt.txt"))).toBe("\x1br")

  // Ctrl+Alt+A hides the sidebar, and the Pane's close button names
  // Ctrl+Alt+W.
  await page.keyboard.press("Control+Alt+KeyA")
  await expect(sidebarOf(page)).toBeHidden()
  await expect(
    terminal.locator('header button[data-tip^="Close"]')
  ).toHaveAttribute("data-tip", "Close (Ctrl+Alt+W)")
})

test("a server started in a terminal shows on the bar, opens in a browser Pane and stops", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  await expect(
    page.getByRole("region", { name: "New", exact: true })
  ).toBeVisible()
  await openNew(page, "Terminal")
  const screen = terminalTile(page).getByRole("region", {
    name: "Terminal screen",
  })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type(
    `node -e "require('http').createServer((q, s) => s.end('served')).listen(0, '127.0.0.1', function () { console.log(' port ' + this.address().port + ' ') })" > served.txt 2>&1`
  )
  await page.keyboard.press("Enter")
  const served = join(dir, "root", "Work", "served.txt")
  await expect.poll(() => read(served)).toMatch(/ port \d+ /)
  const port = read(served)!.match(/ port (\d+) /)![1]!

  // The bar says its port, and its list who started it.
  const bar = page.getByRole("banner")
  const widget = bar.getByRole("button", { name: `Servers: localhost:${port}` })
  await expect(widget).toHaveText(`:${port}`)
  await widget.click()
  const row = page.getByRole("menuitem", {
    name: new RegExp(`^localhost:${port}`),
  })
  await expect(row).toContainText("Terminal · node -e")
  await page.screenshot({ path: "test-results/26-servers.png" })
  await row.click()
  await expect(page.getByRole("textbox", { name: "Address" })).toHaveValue(
    new RegExp(`^localhost:${port}/?$`)
  )

  // Its square stops it, and the bar has nothing more to say.
  await widget.click()
  await row.hover()
  await row.getByRole("button", { name: `Stop localhost:${port}` }).click()
  await expect(widget).toBeHidden()
})

test("Run in a Task of no Project opens a terminal beside the chat even with a saved Solo preference (ADR 0102, decision 3)", async () => {
  window = await startWindow({
    files: { "config/tiling.toml": 'flow = "solo"\n' },
  })
  const { page } = window
  const { composer } = await scratchTask(window)
  const thread = nextCard(page)
    .locator("section[data-tile]")
    .filter({ has: page.getByRole("log") })
  // The reply starts with “You said: ”, so a fence cannot.
  await composer.fill("Some code:\n\n```bash\necho hi >> said.txt\n```")
  await composer.press("Enter")
  const block = thread.locator("[data-quotable] [data-streamdown=code-block]")
  await block.getByRole("button", { name: "Run", exact: true }).click()
  const terminal = terminalTile(page)
  await expect(terminal).toBeVisible()
  await expect(nextCard(page).locator("[data-carries]")).toHaveAttribute(
    "data-carries",
    (await terminal.getAttribute("data-tile"))!
  )
  await expect(thread).toBeInViewport()
})
