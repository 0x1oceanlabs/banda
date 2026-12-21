/**
 * The view is the device's (ADR 0127, decision 3; WS5): two windows on one
 * engine share the work and the arrangement, and nothing of what each one
 * shows. Solo is turned on and off in the window it is done in and writes
 * no file and no arrangement, and only the window in front tidies.
 *
 * A second window of the same app is the same device: the same page on
 * the same engine, with a controller and a view of its own, and the
 * first one's storage and arrangement. A browser at the door is another
 * device, and its arrangement is its own (part b).
 */
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import {
  type ElectronApplication,
  expect,
  type Page,
  test,
} from "@playwright/test"
import { standInGh } from "./gh"
import {
  agentAnswers,
  call,
  cardTask,
  firstThread,
  FREE,
  openTerminal,
  sharesOf,
  sidebarOf,
  startAgent,
  startWindow,
  textOf,
  threadNamed,
  type Window,
  workspaceNames,
  widths,
  doorOf,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** The look whose new column takes half the screen, so the row and Solo
 * draw two Threads apart. */
const HALVES = widths('default = "1/2"')

/** The Flow's button on the bar. */
const flowOf = (page: Page) =>
  page.getByRole("banner").getByRole("button", { name: /^Flow: / })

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

test("Solo turned on in one window leaves a second window on the same engine as it was, writes no file and no arrangement, and is there after a restart (ADR 0127, decision 3)", async () => {
  window = await startWindow({ old: true, files: HALVES })
  const { app, page, dir } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello a")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello a")).toBeVisible()
  await startAgent(page, "hello b")
  await expect(page.getByText("You said: hello b")).toBeVisible()
  /** The two Threads' shares of the screen, as `page` draws them. */
  const shares = (page: Page) =>
    sharesOf(
      page.getByRole("region", { name: "hello a", exact: true }),
      page.getByRole("region", { name: "hello b", exact: true })
    )
  const other = await another(app)
  await expect(other.getByText("You said: hello b")).toBeVisible()
  // The row in both: each Thread takes its half.
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Row")
  await expect(flowOf(other)).toHaveAccessibleName("Flow: Row")
  await expect.poll(() => shares(page)).toEqual([50, 50])
  await expect.poll(() => shares(other)).toEqual([50, 50])
  const file = join(dir, "config/tiling.toml")
  const before = arrangement(window)

  // Solo by its key in the first: each Thread fills its screen, and the
  // second is as it was.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Solo")
  await expect.poll(() => shares(page)).toEqual([100, 100])
  await expect(flowOf(other)).toHaveAccessibleName("Flow: Row")
  expect(await shares(other)).toEqual([50, 50])

  // Solo by the bar's menu in the second, and the row again in the
  // first: each window its own, both ways.
  await flowOf(other).click()
  await other.getByRole("menuitemradio", { name: /^Solo/ }).click()
  await expect(flowOf(other)).toHaveAccessibleName("Flow: Solo")
  await expect.poll(() => shares(other)).toEqual([100, 100])
  await other.keyboard.press("Escape")
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Row")
  await expect.poll(() => shares(page)).toEqual([50, 50])
  await expect(flowOf(other)).toHaveAccessibleName("Flow: Solo")
  expect(await shares(other)).toEqual([100, 100])

  // Nothing of it was written: the file says no Flow, and the engine's
  // arrangement is as it was, to the letter.
  expect(textOf(file)).not.toMatch(/^flow\s*=/m)
  expect(arrangement(window)).toBe(before)

  // Solo once more, and Banda started again: this device has the Solo it
  // had, with the file still saying none.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Solo")
  // Both windows' starts went well, as the test says: it is over before
  // Banda does (ADR 0039).
  await page.evaluate(() => localStorage.removeItem("banda.starts"))
  await app.close()
  window = await startWindow({ old: true, files: HALVES, dir })
  await expect(flowOf(window.page)).toHaveAccessibleName("Flow: Solo")
  await expect.poll(() => shares(window.page)).toEqual([100, 100])
  expect(textOf(file)).not.toMatch(/^flow\s*=/m)
})

test('`flow = "solo"` in tiling.toml is the Person\'s default: a window that has not chosen starts in Solo, the row chosen in one leaves the other in Solo, and a window back at the default follows the file again (ADR 0127, decision 3)', async () => {
  window = await startWindow({
    old: true,
    files: { "config/tiling.toml": 'flow = "solo"\n' },
  })
  const { app, page, dir } = window
  await firstThread(page)
  const other = await another(app)
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Solo")
  await expect(flowOf(other)).toHaveAccessibleName("Flow: Solo")

  // The row here, by the key: the file keeps the Person's default, and
  // the other window is in Solo still.
  const file = join(dir, "config/tiling.toml")
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Row")
  await expect(flowOf(other)).toHaveAccessibleName("Flow: Solo")
  expect(textOf(file)).toMatch(/^flow = "solo"$/m)
  // Its own choice holds over the default written again.
  window.banda("settings", "set", "tiling.toml", "flow", "solo")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Row")

  // Back in Solo, the window is at the default and follows it again: the
  // row written as Settings' row and `banda settings set` write it is
  // its row, and Solo its Solo. (Main tells a change of a settings file
  // to its own window, so only the first is read here.)
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Solo")
  expect(textOf(file)).toMatch(/^flow = "solo"$/m)
  window.banda("settings", "set", "tiling.toml", "flow", "row")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Row")
  window.banda("settings", "set", "tiling.toml", "flow", "solo")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Solo")

  // Free is how the engine places, the Person's: picked on the bar, it
  // is written, and from free Solo's key takes the row with it.
  await flowOf(page).click()
  await page.getByRole("menuitemradio", { name: /^Free/ }).click()
  await page.keyboard.press("Escape")
  await expect.poll(() => textOf(file)).toMatch(/^flow = "free"$/m)
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Free")
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect.poll(() => textOf(file)).toMatch(/^flow = "row"$/m)
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Solo")
})

test("only the window in front tidies: the empty workspace the Person looks at stays while a window behind shows another, and that window tidies once it comes to the front (ADR 0087, decision 10)", async () => {
  window = await startWindow({ old: true, files: FREE })
  const { app, page } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  // A terminal on a workspace of its own, under the Thread's.
  const bar = (page: Page) =>
    page.getByRole("navigation", { name: "Workspaces" })
  await bar(page).getByRole("button", { name: "New workspace" }).click()
  await openTerminal(page)
  await expect
    .poll(() => kept(window))
    .toEqual([["agents.task"], ["terminal.terminal"], []])

  // A second window shows the Thread's workspace, behind the first.
  const other = await another(app)
  await bar(other).getByRole("button", { name: "Workspace 1" }).click()
  await expect(other.getByText("You said: hello")).toBeInViewport()
  const below = other
    .getByRole("group", { name: "Workspace 2", includeHidden: true })
    .locator("[data-tile]")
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
  expect(await workspaceNames(page)).toEqual([
    "Workspace 1",
    "Workspace 2",
    "New workspace",
  ])

  // The Person goes to the second window: in front, it tidies then.
  await setFront(page, false)
  await setFront(other, true)
  await expect.poll(() => kept(window)).toEqual([["agents.task"], []])
})

test("a browser at the door has an arrangement of its own: what it opens is not in the window's, nor the window's in its, and what an Agent opens shows in each that shows its Task (ADR 0127, decision 3)", async () => {
  test.setTimeout(120_000)
  window = await startWindow({ old: true, files: FREE })
  const { app, page } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  await expect.poll(() => kept(window)).toEqual([["agents.task"], []])

  // A browser, another device: a window with no desktop behind its page,
  // at the door, allowed as the Person does.
  const { url } = await page.evaluate(() =>
    (
      globalThis as unknown as {
        banda: { engine: () => Promise<{ url: string }> }
      }
    ).banda.engine()
  )
  const door = doorOf(url, { old: true })
  const [tab] = await Promise.all([
    app.waitForEvent("window"),
    app.evaluate(({ BrowserWindow }, door) => {
      const browser = new BrowserWindow({ show: false })
      void browser.loadURL(door)
    }, door),
  ])
  const card = tab.locator('[data-pairing="asked"]')
  await expect(card).toBeAttached()
  const code = (await card.getByLabel("Code").textContent())!
  window.banda("call", "network.allow", "--params", JSON.stringify({ code }))

  // It starts on a desk of its own, with a Thread of its own: the
  // window's Thread is not on it, and its Thread is not in the window's
  // arrangement, which is the one a program on the machine reads.
  const boxes = (of: Page) =>
    of.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(boxes(tab)).toHaveCount(1, { timeout: 30_000 })
  await expect(tab.getByText("You said: hello")).toHaveCount(0)
  await expect(boxes(page)).toHaveCount(1)
  expect(kept(window)).toEqual([["agents.task"], []])

  // A terminal the Person opens in the window is the window's alone.
  await openTerminal(page)
  await expect
    .poll(() => kept(window).flat())
    .toEqual(["agents.task", "terminal.terminal"])
  await expect(page.locator("[data-tile]")).toHaveCount(2)
  await page.waitForTimeout(600)
  await expect(tab.locator("[data-tile]")).toHaveCount(1)

  // What the Task's Agent opens shows beside the Task on each device
  // that shows it, as one Pane: in the window, and in the browser once
  // the Person opened the Task there. The browser is never shown, so its
  // click is said.
  const { pane: diff } = await agentAnswers(window, "open_pane", {
    kind: "git.diff",
    args: { scope: { kind: "changes" } },
  })
  const shown = (of: Page, pane: string) => of.locator(`[data-tile="${pane}"]`)
  await expect(shown(page, diff)).toHaveAttribute("data-marked", "true")
  await expect(tab.locator("[data-tile]")).toHaveCount(1)
  await sidebarOf(tab).getByText("hello").first().dispatchEvent("click")
  await expect(tab.getByText("You said: hello")).toBeAttached()
  const { pane: file } = await agentAnswers(window, "open_pane", {
    kind: "files.file",
    args: { path: "notes.md" },
  })
  await expect(shown(page, file)).toBeAttached()
  await expect(shown(tab, file)).toHaveAttribute("data-marked", "true")
  await expect(shown(tab, diff)).toHaveCount(0)
  // And its close takes it from both.
  await agentAnswers(window, "close_pane", { pane: file })
  await expect(shown(page, file)).toHaveCount(0)
  await expect(shown(tab, file)).toHaveCount(0)
})

test("two windows see the same warning after a lost reply and one retry posts once (#4397)", async () => {
  const bin = standInGh(`
const fs = require("node:fs")
const sent = __dirname + "/comments"
const query = process.argv.find(arg => arg.startsWith("query=")) ?? ""
const data = { repository: { isPrivate: true, issueOrPullRequest: { id: "I_8" } } }
if (query.includes("addComment(")) {
  fs.appendFileSync(sent, "x")
  if (fs.statSync(sent).size === 1) process.exit(1)
  const url = "https://github.com/o/r/issues/8#issuecomment-1"
  data.addComment = { commentEdge: { node: { url } } }
}
console.log(JSON.stringify({ data }))
`)
  window = await startWindow({ env: { PATH: `${bin}:${process.env.PATH}` } })
  const { page, app } = window
  const { card } = await cardTask(window, "Release")
  const ask = (title: string, pick: boolean) =>
    call(window, "agents.ask", {
      task: threadNamed(window, "Release")!.id,
      title,
      about: "All checks passed.",
      on: "https://github.com/o/r/issues/8",
      choices: [{ name: "Ship", pick }, { name: "Wait" }],
    })
  // Its switch is off as each Question comes: with it so, a choice answers
  // at once, as with no page, and nothing is posted.
  const post = card.getByRole("switch", { name: "Also post on o/r#8" })
  ask("Freeze today?", false)
  await expect(post).not.toBeChecked()
  await card.getByRole("radio", { name: /^Wait/ }).click()
  await expect(post).toHaveCount(0)
  ask("Ship today?", true)
  await expect(post).not.toBeChecked()
  expect(existsSync(join(bin, "comments"))).toBe(false)
  await post.click()
  await card.getByRole("button", { name: /^Answer and post/ }).click()
  const warning = (page: Page) =>
    page.getByText(
      "Your comment may already be on GitHub. Posting again could create a duplicate."
    )
  await expect(warning(page)).toBeVisible()
  const other = await another(app)
  await expect(warning(other)).toBeVisible()
  // Catch both links at the page, without launching a browser.
  const links = await page.evaluateHandle(() => {
    const urls: string[] = []
    globalThis.open = (url) => {
      urls.push(String(url))
      return null
    }
    return urls
  })
  await page.getByRole("button", { name: "Check o/r#8" }).click()
  await expect
    .poll(() => links.jsonValue())
    .toEqual(["https://github.com/o/r/pull/8"])
  const comments = () => readFileSync(join(bin, "comments"), "utf8")
  expect(comments()).toBe("x")
  await other.getByRole("button", { name: "Post again" }).click()
  for (const view of [page, other]) {
    await expect(
      view.getByRole("button", { name: "Open the comment on o/r#8" })
    ).toBeVisible()
    await expect(warning(view)).toHaveCount(0)
    await expect(view.getByRole("button", { name: "Post again" })).toHaveCount(
      0
    )
  }
  await page.getByRole("button", { name: "Open the comment on o/r#8" }).click()
  await expect
    .poll(() => links.jsonValue())
    .toEqual([
      "https://github.com/o/r/pull/8",
      "https://github.com/o/r/issues/8#issuecomment-1",
    ])
  expect(comments()).toBe("xx")
})
