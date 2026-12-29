/**
 * The view is the device's (ADR 0127, decision 3; WS5): two windows on one
 * engine share the work and the arrangement, and nothing of what each one
 * shows. Only the window in front tidies.
 *
 * A second window of the same app is the same device: the same page on
 * the same engine, with a controller and a view of its own, and the
 * first one's storage and arrangement. A browser at the door is another
 * device, and its arrangement is its own (part b).
 */

import {
  type ElectronApplication,
  expect,
  type Page,
  test,
} from "@playwright/test"
import {
  agentAnswers,
  cardTask,
  FREE,
  lineOf,
  nextCard,
  openTerminal,
  startWindow,
  type Window,
  doorOf,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** A second window on the same engine, opened as the first was. */
async function another(app: ElectronApplication): Promise<Page> {
  const opened = app.waitForEvent("window")
  await app.evaluate(({ app, BrowserWindow }) => {
    const first = BrowserWindow.getAllWindows()[0]!.webContents
    const second = new BrowserWindow({
      // Shown, as main's own: a window never shown draws no frame, and
      // takes what the engine says only as something else draws it.
      width: 1280,
      height: 800,
      // As main opens a window that shows the page (`pageWindow`).
      webPreferences: {
        preload: `${app.getAppPath()}/out/preload.cjs`,
        sandbox: true,
        contextIsolation: true,
        nodeIntegration: false,
      },
    })
    void second.loadURL(first.getURL())
  })
  const page = await opened
  await page.setViewportSize({ width: 1280, height: 800 })
  return page
}

/** The Person is in front of `page`'s window, or not: a headless window
 * says it has the desktop's focus whatever the others do, so the test
 * says which one has. */
async function setFront(page: Page, front: boolean) {
  await page.evaluate((front) => {
    Document.prototype.hasFocus = () => front
    globalThis.dispatchEvent(new Event(front ? "focus" : "blur"))
  }, front)
}

type Kept = { id: string; columns: { panes: { kind: string }[] }[] }

/** The workspaces as the engine keeps them, with all it says of them. */
function arrangement(window: Window): string {
  return window.banda("call", "workspaces.list")
}

/** Each workspace's kinds of Pane, from the top, as the engine keeps
 * them. */
function kept(window: Window): string[][] {
  const { ok } = JSON.parse(arrangement(window)) as {
    ok: { workspaces: Kept[] }
  }
  return ok.workspaces.map((workspace) =>
    workspace.columns.flatMap((column) => column.panes.map((one) => one.kind))
  )
}

test("only the window in front tidies: the empty workspace the Person looks at stays while a window behind shows another, and that window tidies once it comes to the front (ADR 0087, decision 10)", async () => {
  window = await startWindow({ files: FREE })
  const { app, page } = window
  const { card } = await cardTask(window)
  await expect(card.getByText("You said: hello")).toBeVisible()
  window.banda("act", "workspace.new")
  await expect(card.getByText("Nothing open")).toBeVisible()
  await openTerminal(page)
  await expect
    .poll(() => kept(window))
    .toEqual([["agents.task"], ["terminal.terminal"], []])

  // A second window shows the Thread's workspace, behind the first.
  const other = await another(app)
  await lineOf(other, "hello").click()
  await expect(other.getByText("You said: hello")).toBeInViewport()
  const below = nextCard(other)
    .locator("section[data-tile]")
    .filter({ has: other.locator('[aria-label="Terminal screen"]') })
  await expect(below).toHaveCount(1)
  await setFront(other, false)
  await setFront(page, true)

  // The Person closes the terminal: its workspace is empty, and they
  // look at it still. The window behind lets it be, though it shows
  // another: its tidy would keep its own and take this one away.
  await page.keyboard.press("Alt+KeyW")
  await expect.poll(() => kept(window)).toEqual([["agents.task"], [], []])
  // It heard the terminal go, and has had the time to send its own.
  await expect(below).toHaveCount(0)
  await page.waitForTimeout(600)
  expect(kept(window)).toEqual([["agents.task"], [], []])
  await expect(card.getByText("Nothing open")).toBeVisible()

  // The Person goes to the second window: in front, it tidies then.
  await setFront(page, false)
  await setFront(other, true)
  await expect.poll(() => kept(window)).toEqual([["agents.task"], []])
})

test("a browser at the door has an arrangement of its own: what it opens is not in the window's, nor the window's in its, and what an Agent opens shows in each that shows its Task (ADR 0127, decision 3)", async () => {
  test.setTimeout(120_000)
  window = await startWindow()
  const { app, page } = window
  const { card } = await cardTask(window)
  await expect(card.getByText("You said: hello")).toBeVisible()
  await expect.poll(() => kept(window).flat()).toEqual(["agents.task"])

  // A browser, another device: a window with no desktop behind its page,
  // at the door, allowed as the Person does.
  const { url } = await page.evaluate(() =>
    (
      globalThis as unknown as {
        banda: { engine: () => Promise<{ url: string }> }
      }
    ).banda.engine()
  )
  const door = doorOf(url)
  const [tab] = await Promise.all([
    app.waitForEvent("window"),
    app.evaluate(({ BrowserWindow }, door) => {
      const browser = new BrowserWindow({ show: false })
      void browser.loadURL(door)
    }, door),
  ])
  const asked = tab.locator('[data-pairing="asked"]')
  await expect(asked).toBeAttached()
  const code = (await asked.getByLabel("Code").textContent())!
  window.banda("call", "network.allow", "--params", JSON.stringify({ code }))

  // It starts with a New Task of its own, which is not in the window's
  // arrangement, the one a program on the machine reads while the Person
  // is there; and the window's Task is not open in it. A window never
  // shown has no size.
  await tab.setViewportSize({ width: 1280, height: 800 })
  const tabs = (of: Page) => nextCard(of).locator("[data-carries]")
  await expect(
    nextCard(tab).getByRole("region", { name: "New", exact: true })
  ).toBeVisible({ timeout: 30_000 })
  await expect(tab.getByText("You said: hello")).toHaveCount(0)
  expect(kept(window).flat()).toEqual(["agents.task"])

  // A terminal the Person opens beside the Task in the window is the
  // window's alone, once the Person opened the Task in the browser too.
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Terminal", exact: true }).click()
  await expect
    .poll(() => kept(window).flat())
    .toEqual(["agents.task", "terminal.terminal"])
  await expect(tabs(page)).toHaveCount(1)
  await lineOf(tab, "hello").dispatchEvent("click")
  await expect(tab.getByText("You said: hello")).toBeVisible()
  await page.waitForTimeout(600)
  await expect(tabs(tab)).toHaveCount(0)

  // And Files opened in the browser is the browser's.
  await tab.keyboard.press("Alt+KeyE")
  await expect(tabs(tab)).toHaveText(["Work"])
  await page.waitForTimeout(600)
  // A program on the machine now reads the browser's, where the Person
  // was last (#4637): the window is asked by what it shows.
  await expect(tabs(page)).toHaveText(["sh"])

  // What the Task's Agent opens shows beside the Task on each device
  // that shows it, as one Pane, and its close takes it from both.
  const { pane: file } = await agentAnswers(window, "open_pane", {
    kind: "files.file",
    args: { path: "notes.md" },
  })
  const shown = (of: Page) => nextCard(of).locator(`[data-carries="${file}"]`)
  await expect(shown(page)).toBeAttached()
  await expect(shown(tab)).toBeAttached()
  await expect(tabs(tab)).toHaveCount(2)
  await agentAnswers(window, "close_pane", { pane: file })
  await expect(shown(page)).toHaveCount(0)
  await expect(shown(tab)).toHaveCount(0)
})
