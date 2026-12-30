import { createHash, generateKeyPairSync } from "node:crypto"
import { existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import {
  type ElectronApplication,
  expect,
  type Locator,
  type Page,
  test,
} from "@playwright/test"
import {
  agentAnswers,
  agentCalls,
  agentSays,
  asItIs,
  bandaMenu,
  cardTask,
  deadPort,
  FREE,
  GLASS,
  lineOf,
  openNew,
  pressInPage,
  SANDBOXED,
  sidebarOf,
  sized,
  startWindow,
  textOf,
  toSection,
  wallpaper,
  type Window,
} from "./window"

let window: Window
let site: Server | undefined

test.afterEach(async () => {
  await window?.close()
  site?.close()
})

/** Serves `pages` on 127.0.0.1, a `.bin` one as a file to save, its end
 * a second late where it is `.slow.bin`, and a `.js` one as a script;
 * a `.never` one is never answered. Returns its address. */
async function serve(pages: Record<string, string>): Promise<string> {
  site = createServer((request, response) => {
    if (request.url?.endsWith(".never")) return
    const body = pages[request.url ?? "/"]
    const file = request.url?.endsWith(".bin")
    const script = request.url?.endsWith(".js")
    response.writeHead(body === undefined ? 404 : 200, {
      "content-type": file
        ? "application/octet-stream"
        : script
          ? "text/javascript"
          : "text/html",
      ...(file && { "content-disposition": "attachment" }),
    })
    if (body === undefined || !request.url?.endsWith(".slow.bin"))
      return response.end(body ?? "<title>Missing</title>")
    response.write(body)
    setTimeout(() => response.end(), 1000)
  })
  await new Promise<void>((done) => site!.listen(0, "127.0.0.1", done))
  return `http://127.0.0.1:${(site.address() as AddressInfo).port}`
}

/** Runs `code` in each browser page; returns what each gave. */
function inPages(app: ElectronApplication, code: string): Promise<unknown[]> {
  return app.evaluate(({ webContents }, code) => {
    const pages = webContents
      .getAllWebContents()
      .filter((contents) => contents.getType() === "webview")
    // As the Person's own act: Chromium skips pages left without one when
    // it goes back.
    return Promise.all(pages.map((page) => page.executeJavaScript(code, true)))
  }, code)
}

/** The page held in `slot` lies over it, in place and size. Both are
 * read each time: the tile may still be moving, as when it opens. */
/** The page `slot` holds waits out of sight, parked off the window. */
const outOfSight = (slot: Locator) =>
  expect
    .poll(async () => {
      const id = await slot.getAttribute("data-holds")
      const box = await slot
        .page()
        .locator(`[data-held-by="${id}"]`)
        .boundingBox()
      return box !== null && box.x + box.width > 0
    })
    .toBe(false)

const liesOver = (slot: Locator) =>
  expect
    .poll(async () => {
      const id = await slot.getAttribute("data-holds")
      const [box, under] = await Promise.all([
        slot.page().locator(`[data-held-by="${id}"]`).boundingBox(),
        slot.boundingBox(),
      ])
      return box && under
        ? Math.abs(box.x - under.x) +
            Math.abs(box.y - under.y) +
            Math.abs(box.width - under.width) +
            Math.abs(box.height - under.height)
        : Infinity
    })
    .toBeLessThan(1)

/** The new window's first run: a browser opened by its key beside the
 * first Arc's draft, which has the keys first. Returns its address bar. */
async function browserByArc(page: Page): Promise<Locator> {
  await page
    .getByRole("region", { name: "Arc" })
    .getByRole("textbox", { name: "Message to Fake AI" })
    .click()
  return openBrowser(page)
}

/** Opens a browser beside the Task in focus, in either window; returns its
 * address bar. */
async function openBrowser(page: Page): Promise<Locator> {
  // Alt+Shift+Return, as Omarchy's Super+Shift+Return.
  await page.keyboard.press("Alt+Shift+Enter")
  return addressBar(page)
}

/** One browser here: its row's address, whatever the tile is named. */
function addressBar(page: Page): Locator {
  return page.getByRole("textbox", { name: "Address" })
}

/**
 * From now on a webview made after this does not know its web contents
 * as it attaches, as where Electron says so before it answers with their
 * ID (#3725): the first ask of each throws. `missed` says how many did; a
 * webview there already, asked again late on a slow machine, is not one.
 */
const attachLate = (page: Page) =>
  page.evaluate(() => {
    const its = customElements.get("webview")!.prototype as {
      getWebContentsId(): number
    }
    const real = its.getWebContentsId
    const there = new Set<unknown>(document.querySelectorAll("webview"))
    const asked = new Set()
    Object.assign(globalThis, { attachedLate: asked })
    its.getWebContentsId = function () {
      if (there.has(this) || asked.has(this)) return real.call(this)
      asked.add(this)
      throw new Error("not yet")
    }
  })
const missed = (page: Page) =>
  page.evaluate(
    () =>
      (globalThis as unknown as { attachedLate: Set<unknown> }).attachedLate
        .size
  )

/**
 * A tab of the Person's at `url`, lent to the Task named `task`; its ID,
 * as `browser_tabs` lists it. The window holds no tab of an Agent's own,
 * which are its machine's (ADR 0132, slice 4): an Agent drives a tab
 * there only while the Person lends it one. The first is a browser
 * beside the Task, the next a tab of that browser; the Person's focus
 * goes back to the Task.
 */
async function lentTab(
  window: Window,
  url: string,
  task: RegExp = /hello/
): Promise<number> {
  const { page } = window
  const listed = (): Promise<{ id: number; url: string }[]> =>
    agentAnswers(window, "browser_tabs", {})
  const before = (await listed()).map((tab) => tab.id)
  let bar = addressBar(page)
  if (await bar.count()) {
    await page.getByRole("button", { name: "New tab", exact: true }).click()
    await expect(bar).toHaveValue("")
  } else bar = await openBrowser(page)
  await bar.fill(url)
  await bar.press("Enter")
  await page.getByRole("button", { name: "Lend this tab to a Task" }).click()
  await page.getByRole("menu").getByRole("menuitem", { name: task }).click()
  // A tab is lent before its page has come, and an Agent is refused a
  // lent tab that shows no web page: the tab is theirs once it shows one.
  let lent: number | undefined
  await expect
    .poll(async () => {
      lent = (await listed()).find(
        (tab) => !before.includes(tab.id) && tab.url.startsWith("http")
      )?.id
      return lent
    })
    .toBeDefined()
  await page.getByRole("textbox", { name: "Message to Fake AI" }).click()
  return lent!
}

test("a Person browses in a Pane that keeps its page wherever it moves", async () => {
  const address = await serve({
    "/": '<title>Alpha</title><a href="/beta">Beta</a>',
    "/beta": "<title>Beta</title><p>The second page</p>",
  })
  window = await startWindow()
  const { app, page } = window
  const { composer } = await cardTask(window, "start")
  await sized(window, 1440)

  // A new browser waits for an address.
  const bar = await openBrowser(page)
  await expect(bar).toBeFocused()
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")

  // The row shows the site; the tile and its tab are named by the page.
  const alpha = page.getByRole("region", { name: "Alpha" })
  await expect(alpha).toBeVisible()
  await expect(bar).toHaveValue(address.replace("http://", ""))
  await expect.poll(() => inPages(app, "document.title")).toEqual(["Alpha"])

  // The page lies over its slot, inside the tile.
  const slot = page.locator("[data-holds]")
  const held = page.locator("[data-held-by]")
  const over = () => liesOver(slot)
  await over()

  // It goes and comes back.
  await inPages(app, "document.querySelector('a').click()")
  const beta = page.getByRole("region", { name: "Beta" })
  await expect(beta).toBeVisible()
  await beta.getByRole("button", { name: "Back" }).click()
  await expect(alpha).toBeVisible()
  await inPages(app, "window.kept = 'yes'")

  // A click in the page focuses its tile. Banda's Alt keys and the
  // browser's own work while the page has the keys.
  const agent = page.locator("section[data-tile]").filter({
    has: page.getByRole("textbox", { name: "Message to Fake AI" }),
  })
  await composer.click()
  await expect(agent).toHaveAttribute("data-focused", "true")
  await held.click()
  await expect(alpha).toHaveAttribute("data-focused", "true")
  await expect.poll(() => inPages(app, "document.hasFocus()")).toEqual([true])
  await pressInPage(app, "L", ["control"])
  await expect(bar).toBeFocused()
  await bar.press("Escape")
  await pressInPage(app, "Left", ["alt"])
  await expect(agent).toHaveAttribute("data-focused", "true")

  // The page follows its slot wherever the window puts it: the sidebar
  // hides and shows, the window takes another size, the overview opens and
  // closes.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const left = async () => (await slot.boundingBox())?.x
  const docked = await left()
  await page.keyboard.press("Alt+KeyA")
  await expect(sidebar).toBeHidden()
  await expect.poll(left).not.toBe(docked)
  await over()
  await page.keyboard.press("Alt+KeyA")
  await expect(sidebar).toBeVisible()
  await over()
  await sized(window, 1280, 700)
  await over()
  await sized(window, 1440)
  await over()
  const overview = page.locator("[data-overview]")
  await page.keyboard.press("Alt+KeyO")
  await expect(overview).toBeVisible()
  // Under it the page waits out of sight.
  await outOfSight(slot)
  await page.keyboard.press("Escape")
  await expect(overview).toHaveCount(0)
  await over()
  await expect(agent).toHaveAttribute("data-focused", "true")

  await page.keyboard.press("Alt+ArrowRight")
  await expect(alpha).toHaveAttribute("data-focused", "true")
  await expect.poll(() => inPages(app, "document.hasFocus()")).toEqual([true])

  // Another Task in the card and the first one back, it is the same page,
  // not opened again.
  await cardTask(window, "second")
  await expect(alpha).toBeHidden()
  await outOfSight(slot)
  await lineOf(page, "start").click()
  await expect(alpha).toBeVisible()
  await over()
  expect(await inPages(app, "window.kept")).toEqual(["yes"])

  // Closed, its page goes.
  await held.click()
  await expect.poll(() => inPages(app, "document.hasFocus()")).toEqual([true])
  await pressInPage(app, "W", ["alt"])
  await expect(alpha).toBeHidden()
  // Read while it goes, it answers with an error: read again.
  const gone = () => inPages(app, "1").catch(() => null)
  await expect.poll(gone).toEqual([])
})

test("in the new window a Person's page loads in the card, waits under the overview, keeps its document while its panel is hidden, and loads in a window of its own; an App's site does too (#4402)", async () => {
  const address = await serve({
    "/": "<title>Alpha</title><p>A page</p>",
    "/site": "<title>Notes site</title><p>An App's page</p>",
  })
  window = await startWindow()
  const { app, page, dir } = window
  await page.setViewportSize({ width: 1440, height: 900 })

  // Beside the first Arc's draft, in the card: its page loads, over its
  // slot, in the window's one layer.
  const bar = await browserByArc(page)
  await expect(bar).toBeFocused()
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  const alpha = page.getByRole("region", { name: "Alpha" })
  await expect(alpha).toBeVisible()
  await expect.poll(() => inPages(app, "document.title")).toEqual(["Alpha"])
  // The slot by ID, even when its region is hidden from the role tree.
  const id = await alpha.locator("[data-holds]").getAttribute("data-holds")
  const slot = page.locator(`[data-holds="${id}"]`)
  await liesOver(slot)
  await page.screenshot({ path: "test-results/browser-new-card.png" })

  // The overview, its key pressed in the page, which has the keys, lies
  // over the card: the page waits out of sight under it, and comes back as
  // it goes.
  const held = page.locator(`[data-held-by="${id}"]`)
  await held.click()
  await pressInPage(app, "O", ["alt"])
  await expect(
    page.getByRole("textbox", { name: "Find a Task or a Pane" })
  ).toBeFocused()
  await outOfSight(slot)
  await page.screenshot({ path: "test-results/browser-new-overview.png" })
  await page.keyboard.press("Escape")
  await liesOver(slot)

  // Hide the panel and bring it back. The document is still the same.
  await inPages(app, "window.kept = 'yes'")
  await page.getByRole("button", { name: "Hide the side panel" }).click()
  await outOfSight(slot)
  await page.getByRole("button", { name: "Show the side panel" }).click()
  await liesOver(slot)
  expect(await inPages(app, "window.kept")).toEqual(["yes"])

  // In a window of its own, its page loads there.
  const going = app.waitForEvent("window")
  await alpha.getByRole("button", { name: "In a window of its own" }).click()
  const popped = await going
  await popped.waitForLoadState()
  await popped.setViewportSize({ width: 1100, height: 760 })
  await liesOver(popped.locator("[data-holds]"))
  await popped.screenshot({ path: "test-results/browser-new-own.png" })

  // An App's site, its own page in the Person's profile.
  const folder = join(dir, "root", "Notes")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok.id
  await window.asWindow("workspaces.open", {
    project,
    kind: "browser.site",
    args: { app: "notes", name: "Notes", url: `${address}/site` },
  })
  await sidebarOf(page)
    .getByRole("option", { name: /^Notes/ })
    .click()
  await liesOver(
    page.getByRole("region", { name: "Notes" }).locator("[data-holds]")
  )
  expect(await inPages(app, "document.title")).toContain("Notes site")
  await page.screenshot({ path: "test-results/browser-new-site.png" })
})

test("an App's site goes on where its page stands, in a window of its own and back (#4890)", async () => {
  const address = await serve({
    "/site": '<title>Notes site</title><a href="/site/note">A note</a>',
    "/site/note": "<title>A note</title><p>The note</p>",
  })
  window = await startWindow()
  const { app, page, dir } = window
  const folder = join(dir, "root", "Notes")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok.id
  await window.asWindow("workspaces.open", {
    project,
    kind: "browser.site",
    args: { app: "notes", name: "Notes", url: `${address}/site` },
  })
  await sidebarOf(page)
    .getByRole("option", { name: /^Notes/ })
    .click()
  const notes = page.getByRole("region", { name: "Notes" })
  await liesOver(notes.locator("[data-holds]"))
  await expect
    .poll(() => inPages(app, "document.title"))
    .toEqual(["Notes site"])
  await inPages(app, "document.querySelector('a').click()")
  await expect.poll(() => inPages(app, "document.title")).toEqual(["A note"])

  // Its own window loads the page it stood at, not its site's start.
  const going = app.waitForEvent("window")
  await notes.getByRole("button", { name: "In a window of its own" }).click()
  const popped = await going
  await popped.waitForLoadState()
  await liesOver(popped.locator("[data-holds]"))
  await expect.poll(() => inPages(app, "document.title")).toEqual(["A note"])
  await popped.screenshot({ path: "test-results/browser-site-own.png" })

  // And back in Banda's window, so does it.
  await page.getByRole("button", { name: "Back here" }).first().click()
  await liesOver(notes.locator("[data-holds]"))
  await expect.poll(() => inPages(app, "document.title")).toEqual(["A note"])
})

test("a click in a browser's page gives its Pane the focus in a Task's own window too", async () => {
  const address = await serve({ "/": "<title>Alpha</title><p>A page</p>" })
  window = await startWindow()
  const { app, page } = window
  const { composer } = await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()

  await composer.click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  const alpha = popped.getByRole("region", { name: "Alpha" })
  await liesOver(popped.locator("[data-holds]"))
  await popped.getByRole("textbox", { name: "Message to Fake AI" }).click()
  await expect(alpha).toHaveAttribute("data-focused", "false")
  await popped.locator("[data-held-by]").click()
  await expect(alpha).toHaveAttribute("data-focused", "true")
})

test("a tab has one page, in the window that draws its Pane, and a lend of it ends as it goes out (#4802)", async () => {
  const address = await serve({
    "/": '<title>Alpha</title><a href="/beta">Beta</a>',
    "/beta": "<title>Beta</title><p>The second page</p>",
    "/endless": '<title>Endless</title><img src="/picture.never">',
  })
  window = await startWindow({ files: FREE })
  const { app, page } = window
  const { card, composer } = await cardTask(window, "hello")
  const lent = await lentTab(window, `${address}/`)
  // Read with no script in them: one that loads still runs none. One just
  // made has no address yet.
  const pagesNow = () =>
    app.evaluate(({ webContents }) =>
      webContents
        .getAllWebContents()
        .filter((contents) => contents.getType() === "webview")
        .map(
          (contents) => contents.getURL() && new URL(contents.getURL()).pathname
        )
    )
  // A tab is lent before its page has come.
  await expect.poll(pagesNow).toEqual(["/"])

  // Out: Banda's window lets its page go, and the lend with it. The
  // Agent hears so, and reaches neither page.
  await composer.click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await expect(page.locator("webview")).toHaveCount(0)
  await expect(popped.locator("webview")).toHaveCount(1)
  await expect(
    popped.getByText("The tab you lent closed. This Task no longer sees it")
  ).toBeVisible()
  expect(await agentAnswers(window, "browser_tabs", {})).toEqual([])
  const refused = await agentCalls(window, "browser_snapshot", { tab: lent })
  expect(refused.isError).toBe(true)
  expect(refused.content[0]!.text).toContain(`There is no tab ${lent}`)

  // It goes elsewhere there; back, by its window closed, it stands where
  // that window left it, with one page again.
  await inPages(app, "document.querySelector('a').click()")
  await expect(popped.getByRole("region", { name: "Beta" })).toBeVisible()
  await expect.poll(pagesNow).toEqual(["/beta"])
  await card.getByRole("button", { name: "Back here" }).first().click()
  await expect(page.getByRole("region", { name: "Beta" })).toBeVisible()
  await expect.poll(pagesNow).toEqual(["/beta"])

  // Out again from a page that never ends loading: the tab goes on there.
  await inPages(app, "location.href = '/endless'; 1")
  await expect.poll(pagesNow).toEqual(["/endless"])
  await composer.click()
  const again = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  await expect(page.locator("webview")).toHaveCount(0)
  await expect.poll(pagesNow).toEqual(["/endless"])

  // Its tab closed there, no page of it runs on in that window either.
  const there = await again
  await there
    .getByRole("button", { name: /^Close /, description: /^Close tab/ })
    .click()
  await expect.poll(pagesNow).toEqual([])
})

test("a page in a Task's own window asks there, and goes on once it is answered; a local file it cannot show opens in Files (#4887)", async () => {
  const address = await serve({
    "/": "<title>Alpha</title><p>A page</p>",
  })
  window = await startWindow()
  const { app, page, dir } = window
  // The harness's own client would dismiss the dialog behind Banda's UI.
  const leaves = (each: Page) => each.on("dialog", () => {})
  app.context().on("page", leaves)
  app.context().pages().forEach(leaves)
  const { composer } = await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()
  await composer.click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await liesOver(popped.locator("[data-holds]"))
  await popped.setViewportSize({ width: 1280, height: 800 })

  await inPages(
    app,
    "setTimeout(() => (document.title = confirm('Remove tea?') ? 'Removed' : 'Kept')); 1"
  )
  const asks = popped.getByRole("dialog", { name: /says/ })
  await expect(asks).toContainText("Remove tea?")
  await expect(page.getByRole("dialog", { name: /says/ })).toHaveCount(0)
  await popped.screenshot({ path: "test-results/browser-own-dialog.png" })
  await asks.getByRole("button", { name: "OK", exact: true }).click()
  await expect(asks).toHaveCount(0)
  await expect(popped.getByRole("tab", { name: "Removed" })).toBeVisible()

  const file = join(dir, "conf.toml")
  writeFileSync(file, "x = 1\n")
  await popped.evaluate((url) => {
    const view = document.querySelector("webview") as HTMLElement & {
      loadURL(url: string): Promise<void>
    }
    void view.loadURL(url).catch(() => {})
  }, `file://${file}`)
  await expect(
    popped.getByRole("region", { name: "conf.toml" }).getByText("x = 1")
  ).toBeVisible()
})

test("a tab in a Task's own window: its downloads are listed there and in Banda's window, those before it too, and a site asks over it (#4902)", async () => {
  const address = await serve({
    "/": '<title>Alpha</title><a href="/before.bin">Before</a><a href="/there.bin">There</a>',
    "/before.bin": "before",
    "/there.bin": "there",
  })
  window = await startWindow()
  const { app, page } = window
  const { card, composer } = await cardTask(window, "start")
  const downloads = await downloadsOf(window)
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()
  const saves = async (name: string) => {
    await inPages(app, `document.querySelector('[href="/${name}"]').click()`)
    await expect.poll(() => existsSync(join(downloads, name))).toBe(true)
  }
  /** What `at`'s row lists, the latest first. */
  const lists = async (at: Page, names: string[], picture?: string) => {
    await at.getByRole("button", { name: "Downloads" }).click()
    await expect(at.getByRole("menuitem")).toHaveText(
      names.map((name) => `${name}Show in folder`)
    )
    if (picture)
      await at.screenshot({ path: `test-results/browser-${picture}.png` })
    await at.keyboard.press("Escape")
    await expect(at.getByRole("menuitem")).toHaveCount(0)
  }
  await saves("before.bin")
  await lists(page, ["before.bin"])

  await composer.click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await liesOver(popped.locator("[data-holds]"))
  await popped.setViewportSize({ width: 1280, height: 800 })
  await lists(popped, ["before.bin"])
  await saves("there.bin")
  await lists(popped, ["there.bin", "before.bin"], "own-downloads")

  // The system's dialog, answered here, says the window it stands over.
  await app.evaluate(({ dialog }) => {
    const over: string[] = []
    Object.assign(globalThis, { over })
    dialog.showMessageBox = ((parent: Electron.BrowserWindow) => {
      over.push(new URL(parent.webContents.getURL()).hash)
      return Promise.resolve({ response: 0, checkboxChecked: false })
    }) as unknown as typeof dialog.showMessageBox
  })
  await inPages(
    app,
    "Notification.requestPermission().then((said) => (document.title = said)); 1"
  )
  await expect(popped.getByRole("tab", { name: "granted" })).toBeVisible()
  expect(
    await app.evaluate(() => (globalThis as unknown as { over: string[] }).over)
  ).toEqual([new URL(popped.url()).hash])

  // Back in Banda's window, whose row was not there meanwhile.
  await card.getByRole("button", { name: "Back here" }).first().click()
  await liesOver(page.locator("[data-holds]"))
  await lists(page, ["there.bin", "before.bin"], "downloads")
  // And as its page is drawn again, with no more than an empty tab.
  await pressInPage(app, "T", ["control"])
  await expect(addressBar(page)).toHaveValue("")
  await page.reload()
  await expect(addressBar(page)).toHaveValue("")
  await lists(page, ["there.bin", "before.bin"])
})

test("a link opened behind stays behind, in Banda's window and in a Task's own (#4887)", async () => {
  const link = (to: string) =>
    `<a href="/${to}" style="position:fixed;inset:0">${to}</a>`
  const address = await serve({
    "/": `<title>Alpha</title>${link("beta")}`,
    "/beta": "<title>Beta</title>",
  })
  window = await startWindow()
  const { app, page } = window
  const { composer } = await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()
  /** Ctrl+click on the shown page's link, and the tabs then, by name and
   * whether each shows. */
  const opensBehind = async (at: Page, count: number) => {
    await liesOver(at.locator("[data-holds]"))
    await at.evaluate(() => {
      const view = document.querySelector("webview") as HTMLElement & {
        sendInputEvent(event: object): Promise<void>
      }
      const at = { x: 60, y: 60, button: "left", clickCount: 1 }
      for (const type of ["mouseDown", "mouseUp"])
        void view.sendInputEvent({ ...at, type, modifiers: ["control"] })
    })
    const tabs = at.getByRole("tablist", { name: "Tabs" }).getByRole("tab")
    await expect(tabs).toHaveCount(count)
    // Its page attached by now: that once brought it to the front.
    await at.waitForTimeout(1000)
    await expect(tabs.first()).toHaveAttribute("aria-selected", "true")
  }
  await opensBehind(page, 2)
  await composer.click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await popped.setViewportSize({ width: 1280, height: 800 })
  await opensBehind(popped, 3)
})

test("in the new window a Person's page keeps over its place as the card moves its Pane: along its row, behind another tab and below, the tiles' line, the side panel over the card and hidden, the zoom, the Agent's width and the window's size (#4378)", async () => {
  const address = await serve({ "/": "<title>Alpha</title><p>A page</p>" })
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window, "start")
  await page.setViewportSize({ width: 1440, height: 900 })
  // Files and a browser beside the Agent: two tabs.
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files", exact: true }).click()
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  const alpha = page.getByRole("region", { name: "Alpha" })
  await expect(alpha).toBeVisible()
  // Its slot by the page it holds: a Pane behind another has no region
  // to find it by.
  const holds = await alpha.locator("[data-holds]").getAttribute("data-holds")
  const slot = page.locator(`[data-holds="${holds}"]`)
  await liesOver(slot)
  const tabs = card.locator("[data-tabs='0'] [data-carries]")
  await expect(tabs).toHaveCount(2)
  /** Takes `from` by its middle to `to`, lets go, and waits for what flew
   * to land. */
  const carry = async (from: Locator, to: { x: number; y: number }) => {
    const box = (await from.boundingBox())!
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.mouse.down()
    await page.mouse.move(to.x, to.y, { steps: 8 })
    await page.mouse.up()
    await expect(page.locator("[data-carried]")).toHaveCount(0)
  }

  // Its tab carried along the row, before Files: the page goes with it.
  const first = (await tabs.first().boundingBox())!
  await carry(tabs.last(), { x: first.x + 4, y: first.y + first.height / 2 })
  await expect(tabs.first()).toContainText("Alpha")
  await liesOver(slot)
  // Files in front in the tile, the page waits out of sight; Alpha in
  // front again, it is back.
  await tabs.last().click()
  await outOfSight(slot)
  await tabs.first().click()
  await liesOver(slot)

  // Below: a tile of its own, the page in it.
  const floor = (await card.boundingBox())!
  await carry(tabs.first(), {
    x: floor.x + floor.width - 200,
    y: floor.y + 700,
  })
  await expect(card.locator("[data-tabs='1'] [data-carries]")).toHaveCount(1)
  await liesOver(slot)
  await page.screenshot({ path: "test-results/browser-moves-below.png" })
  // The line between the tiles dragged up: the page grows with its tile.
  const tall = (await slot.boundingBox())!.height
  const rows = card.getByRole("separator", { name: "The upper tile's height" })
  const between = (await rows.boundingBox())!
  await carry(rows, {
    x: between.x + between.width / 2,
    y: between.y + between.height / 2 - 120,
  })
  await expect
    .poll(async () => (await slot.boundingBox())!.height)
    .toBeGreaterThan(tall + 50)
  await liesOver(slot)

  // The side panel over the card, and back beside the Agent.
  await card
    .getByRole("button", { name: "The side panel over the card" })
    .click()
  await liesOver(slot)
  await page.screenshot({ path: "test-results/browser-moves-whole.png" })
  await card.getByRole("button", { name: "Back beside the Agent" }).click()
  await liesOver(slot)

  // Hidden, the page waits out of sight; shown, it is back.
  await card.getByRole("button", { name: "Hide the side panel" }).click()
  await outOfSight(slot)
  await page.getByRole("button", { name: "Show the side panel" }).click()
  await liesOver(slot)

  // Over the whole window by its door, and back in the card.
  await alpha.getByRole("button", { name: /^Over the whole window/ }).click()
  await liesOver(slot)
  await page.screenshot({ path: "test-results/browser-moves-zoom.png" })
  await alpha.getByRole("button", { name: /^Back in the card/ }).click()
  await liesOver(slot)

  // The Agent's width dragged narrower: the page widens with the panel.
  // Then the window made smaller.
  const wide = (await slot.boundingBox())!.width
  const agent = card.getByRole("separator", { name: "The Agent's width" })
  const line = (await agent.boundingBox())!
  await carry(agent, {
    x: line.x + line.width / 2 - 150,
    y: line.y + line.height / 2,
  })
  await expect
    .poll(async () => (await slot.boundingBox())!.width)
    .toBeGreaterThan(wide + 50)
  await liesOver(slot)
  await page.setViewportSize({ width: 1100, height: 760 })
  await liesOver(slot)
})

test("a link to an address this device cannot open says why in plain words, and names that address (#2023)", async () => {
  const port = await deadPort()
  const address = await serve({
    "/": `<title>Alpha</title><a href="http://127.0.0.1:${port}/app">App</a>`,
  })
  window = await startWindow()
  const { app, page } = window
  const bar = await browserByArc(page)
  await bar.fill(address)
  await bar.press("Enter")
  await expect(page.getByTitle("Alpha").first()).toBeVisible()
  await inPages(app, "document.querySelector('a').click()")
  await expect(
    page.getByText(`Nothing answers at 127.0.0.1:${port} on this device.`)
  ).toBeVisible()
  await expect(bar).toHaveValue(`127.0.0.1:${port}`)
})

test("the Agent's width dragged over a browser's page widens the Agent: the page lets the pointer by", async () => {
  const address = await serve({ "/": "<title>Alpha</title><p>A page</p>" })
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()
  const held = page.locator("[data-held-by]")
  await expect(held).toBeVisible()
  const agent = () =>
    card.evaluate((e) => parseFloat(getComputedStyle(e).gridTemplateColumns))
  const before = await agent()

  // The border between the Agent and the panel, dragged far into the
  // page: the page lets it by while it moves, and takes the pointer
  // again after.
  const line = (await card
    .getByRole("separator", { name: "The Agent's width" })
    .boundingBox())!
  const shown = (await held.boundingBox())!
  const y = shown.y + shown.height / 2
  await page.mouse.move(line.x + line.width / 2, y)
  await page.mouse.down()
  await expect(page.locator("html[data-drag]")).toHaveCount(1)
  await expect
    .poll(() => held.evaluate((e) => getComputedStyle(e).pointerEvents))
    .toBe("none")
  await page.mouse.move(shown.x + shown.width / 2, y, { steps: 12 })
  await page.mouse.up()
  await expect(page.locator("html[data-drag]")).toHaveCount(0)
  await expect.poll(agent).toBeGreaterThan(before + shown.width / 4)
  await expect
    .poll(() => held.evaluate((e) => getComputedStyle(e).pointerEvents))
    .toBe("auto")
})

/** The browser's page in the window, clicked so it has the keys: Alt
 * pressed there stays the page's, and the window hears it, the page
 * letting the mouse through while it is held (#4415). */
async function altHeard({ app, page }: Window): Promise<Locator> {
  const held = page.locator("[data-held-by]")
  await expect(held).toBeVisible()
  await held.click()
  await expect.poll(() => inPages(app, "document.hasFocus()")).toEqual([true])
  for (const [type, mod, pointer] of [
    ["keyDown", 1, "none"],
    ["keyUp", 0, "auto"],
  ] as const) {
    await pressInPage(app, "Alt", ["alt"], { types: [type] })
    await expect(page.locator("html[data-mod]")).toHaveCount(mod)
    await expect
      .poll(() => held.evaluate((e) => getComputedStyle(e).pointerEvents))
      .toBe(pointer)
  }
  return held
}

/** Alt held again in the page `held`, and the left button pressed in its
 * middle: the page hears Alt as the keyboard presses it, the mouse holds
 * it as Playwright's. The test moves and lets go. */
async function altPress({ app, page }: Window, held: Locator): Promise<void> {
  const shown = (await held.boundingBox())!
  await pressInPage(app, "Alt", ["alt"], { types: ["keyDown"] })
  await expect(page.locator("html[data-mod]")).toHaveCount(1)
  await page.keyboard.down("Alt")
  await page.mouse.move(shown.x + shown.width / 2, shown.y + shown.height / 2)
  await page.mouse.down()
}

test("with Alt held in a browser's page, the mouse carries its Pane from the page, as by its tab, the tab under the pointer (#4415, #4505)", async () => {
  const address = await serve({ "/": "<title>Alpha</title><p>A page</p>" })
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window, "start")
  await page.setViewportSize({ width: 1440, height: 900 })
  // Files and a browser beside the Agent: two tabs, which a tab carried
  // below splits in two.
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files", exact: true }).click()
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  const alpha = page.getByRole("region", { name: "Alpha" })
  await expect(alpha).toBeVisible()
  const upper = card.locator("[data-tabs='0']")
  const lower = card.locator("[data-tabs='1']")
  await expect(upper.locator("[data-carries]")).toHaveCount(2)
  const held = await altHeard(window)

  // Alt and the left button on the page carry its tab, as a press on the
  // tab does: below, a tile of its own.
  const floor = (await card.boundingBox())!
  await altPress(window, held)
  const hand = { x: floor.x + floor.width - 200, y: floor.y + 700 }
  await page.mouse.move(hand.x, hand.y, { steps: 10 })
  await expect(card.locator("[data-splits=over]")).toBeVisible()
  // Pressed outside the tab, its copy rides with its middle under the
  // pointer, not as far from it as the tab was (#4505).
  await expect
    .poll(async () => {
      const box = (await page.locator("[data-carried]").boundingBox())!
      const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
      return Math.round(Math.hypot(x - hand.x, y - hand.y))
    })
    .toBeLessThan(4)
  await page.screenshot({ path: "test-results/browser-alt-carry.png" })
  await page.mouse.up()
  await page.keyboard.up("Alt")
  await expect(lower.locator("[data-carries]")).toHaveCount(1)
  await expect(upper.locator("[data-carries]")).toHaveCount(1)
  await expect(alpha).toBeVisible()
  // The copy that flew lands, and goes.
  await expect(page.locator("[data-carried]")).toHaveCount(0)
  await page.screenshot({ path: "test-results/browser-alt-carried.png" })
})

test("a browser page is kept apart from Banda", async () => {
  const address = await serve({ "/": "<title>Alpha</title>" })
  window = await startWindow()
  const { app, page } = window
  // Alt+Shift+Return opens a browser too, as Omarchy's Super+Shift+Return.
  const bar = await browserByArc(page)
  await expect(bar).toBeFocused()
  await bar.fill(address)
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()

  // The page reaches nothing of Banda's.
  await expect
    .poll(() => inPages(app, "[typeof window.banda, typeof require]"))
    .toEqual([["undefined", "undefined"]])

  // Banda's page attaches no page outside the browser's profile.
  await page.evaluate((address) => {
    const view = document.createElement("webview")
    view.setAttribute("partition", "persist:other")
    view.setAttribute("src", address)
    document.body.append(view)
  }, address)
  await page.waitForTimeout(500)
  expect(await inPages(app, "location.href")).toEqual([`${address}/`])
})

test("a window whose pages miss their sandbox says so in a line over the page, which leads to its row in Settings and stays away once dismissed", async () => {
  const address = await serve({ "/": "<title>One</title><h1>One</h1>" })
  window = await startWindow()
  const { app, page } = window
  await cardTask(window, "start")
  const says = (step: unknown) =>
    app.evaluate(({ BrowserWindow }, step) => {
      for (const each of BrowserWindow.getAllWindows())
        each.webContents.send("browser.listen", { kind: "unsandboxed", step })
    }, step)
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  const slot = page.locator("[data-holds]")
  await liesOver(slot)
  // This window has its own: it says nothing.
  const line = page.getByRole("group", { name: "Protection" })
  await expect(line).toHaveCount(0)

  const step = "banda browser setup --window '/home/person/banda.AppImage'"
  await says({ state: "needed", line: step })
  await expect(line).toContainText("This browser is missing a protection.")
  // The page gives the line its room, and goes on.
  await liesOver(slot)
  expect(await inPages(app, "document.title")).toEqual(["One"])
  await line.getByRole("button", { name: "Show how" }).click()
  const row = page.locator('[data-key="protection"]')
  await expect(row).toContainText(step)
  await expect(row.getByRole("button", { name: "Run" })).toBeVisible()
  await says({ state: "taken", line: step, at: 1 })
  await expect(row).toContainText("quit Banda and open it again")
  await expect(row.getByRole("button")).toHaveCount(0)
  await page.keyboard.press("Escape")
  await expect(row).toHaveCount(0)
  await expect(line.getByRole("button", { name: "Show how" })).toHaveCount(0)
  // Its words are others, on as many rows as they need.
  await liesOver(slot)

  await line.getByRole("button", { name: "Dismiss" }).click()
  await expect(line).toHaveCount(0)
  await liesOver(slot)
  // Put away as it asked for the restart, it still asks for the step.
  await says({ state: "needed", line: step })
  await line.getByRole("button", { name: "Dismiss" }).click()
  await expect(line).toHaveCount(0)
  await says({ state: "taken", line: step, at: 1 })
  await says({ state: "needed", line: step })
  await expect(line).toHaveCount(0)
})

test("tabs open, show and close as Chrome's, in a row, on the left or on top", async () => {
  const address = await serve({
    "/": '<title>Alpha</title><a id="beta" href="/beta" target="_blank">Beta</a><a id="file" href="/notes.bin">Notes</a><a id="linked" href="/linked.bin" target="_blank">Linked</a>',
    "/beta": "<title>Beta</title>",
    "/gamma": "<title>Gamma</title>",
    "/notes.bin": "notes",
    "/typed.bin": "typed",
    "/linked.bin": "linked",
    "/new.slow.bin": "slow",
  })
  window = await startWindow()
  const { app, page, dir } = window
  await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  const tabs = page.getByRole("tablist", { name: "Tabs" })
  const tab = (name: string) => tabs.getByRole("tab", { name, exact: true })
  await expect(tab("Alpha")).toHaveAttribute("aria-selected", "true")

  // A link for a new tab opens one beside its page, and it shows.
  await inPages(app, 'document.getElementById("beta").click()')
  await expect(tab("Beta")).toHaveAttribute("aria-selected", "true")
  await expect(tabs.getByRole("tab")).toHaveText(["Alpha", "Beta"])

  // Chrome's keys, from the page: Ctrl+Tab, Ctrl+T, Ctrl+W, Ctrl+Shift+T.
  await pressInPage(app, "Tab", ["control"])
  await expect(tab("Alpha")).toHaveAttribute("aria-selected", "true")
  await pressInPage(app, "T", ["control"])
  await expect(bar).toBeFocused()
  await bar.fill(`${address}/gamma`)
  await bar.press("Enter")
  await expect(tab("Gamma")).toHaveAttribute("aria-selected", "true")
  await expect(tabs.getByRole("tab")).toHaveText(["Alpha", "Beta", "Gamma"])
  await pressInPage(app, "W", ["control"])
  await expect(tab("Beta")).toHaveAttribute("aria-selected", "true")
  // The closed tab's page is gone; the one in the background is kept.
  // While it goes, reading it fails: the poll waits on.
  await expect
    .poll(async () =>
      (await inPages(app, "document.title").catch(() => ["(going)"])).sort()
    )
    .toEqual(["Alpha", "Beta"])
  await pressInPage(app, "T", ["control", "shift"])
  await expect(tab("Gamma")).toHaveAttribute("aria-selected", "true")

  // By default the tabs are in a row of their own, under the address.
  const inHeader = page.locator("header").getByRole("tablist", { name: "Tabs" })
  await expect(inHeader).toHaveCount(0)
  await page.screenshot({ path: "test-results/browser-tabs-row.png" })
  // A click shows a tab; the page under the row is its page.
  await tab("Alpha").click()
  await expect(tab("Alpha")).toHaveAttribute("aria-selected", "true")
  await expect(bar).toHaveValue(address.replace("http://", ""))

  // The switch puts the tabs on the left, on top, and back in a row, in
  // browser.toml.
  const file = join(dir, "config/browser.toml")
  await page.getByRole("button", { name: "Tabs on the left" }).click()
  await expect.poll(() => textOf(file)).toMatch(/^tabs = "left"/m)
  await expect(tabs).toHaveAttribute("aria-orientation", "vertical")
  await page.screenshot({ path: "test-results/browser-tabs-left.png" })
  // The rail opens to titles over the page while the pointer rests on it.
  await tabs.hover()
  const titles = page.locator("[data-browser-titles]")
  await expect(titles.getByText("Gamma")).toBeVisible()
  await titles.getByRole("tab", { name: "Beta" }).click()
  await page.screenshot({ path: "test-results/browser-tabs-titles.png" })
  // Leaving the rail closes the titles.
  await bar.hover()
  await expect(titles).toBeHidden()
  await expect(tab("Beta")).toHaveAttribute("aria-selected", "true")
  await page.getByRole("button", { name: "Tabs on top" }).click()
  await expect.poll(() => textOf(file)).toMatch(/^tabs = "top"/m)
  await expect(inHeader).toHaveCount(1)
  await page.screenshot({ path: "test-results/browser-tabs-top.png" })
  await page.getByRole("button", { name: "Tabs in a row of their own" }).click()
  await expect.poll(() => textOf(file)).toMatch(/^tabs = "row"/m)
  await expect(inHeader).toHaveCount(0)
  await expect(tab("Beta")).toHaveAttribute("aria-selected", "true")

  // A download goes to Downloads, and the row shows it.
  const downloads = await downloadsOf(window)
  await tab("Alpha").click()
  await inPages(app, 'document.getElementById("file")?.click()')
  await expect.poll(() => existsSync(join(downloads, "notes.bin"))).toBe(true)
  await page.getByRole("button", { name: "Downloads" }).click()
  await expect(page.getByRole("menuitem", { name: /notes\.bin/ })).toBeVisible()
  await page.keyboard.press("Escape")

  // An address typed that answers a file is saved, and the tab shows
  // again the page it showed: it keeps the address no more (#3366).
  await bar.fill(`${address}/typed.bin`)
  await bar.press("Enter")
  await expect.poll(() => existsSync(join(downloads, "typed.bin"))).toBe(true)
  await expect(bar).toHaveValue(address.replace("http://", ""))
  // A link's new tab that only downloads goes, and its opener shows, as
  // in Chrome.
  await inPages(app, 'document.getElementById("linked")?.click()')
  await expect.poll(() => existsSync(join(downloads, "linked.bin"))).toBe(true)
  await expect(tabs.getByRole("tab")).toHaveText(["Alpha", "Beta", "Gamma"])
  await expect(tab("Alpha")).toHaveAttribute("aria-selected", "true")
  // In a new tab the Person typed it in, the tab is new again, and the
  // file comes whole though its page went.
  await pressInPage(app, "T", ["control"])
  await bar.fill(`${address}/new.slow.bin`)
  await bar.press("Enter")
  await expect(bar).toHaveValue("")
  await expect.poll(() => textOf(join(downloads, "new.slow.bin"))).toBe("slow")
  await tab("Alpha").click()

  // The Pane keeps its tabs: Banda's page drawn again shows them all, and
  // downloads nothing again.
  await page.reload()
  await expect(tabs.getByRole("tab")).toHaveText([
    "Alpha",
    "Beta",
    "Gamma",
    "New Tab",
  ])
  await expect(tab("Alpha")).toHaveAttribute("aria-selected", "true")
  // While the pages before it go, reading them fails.
  const shownTitles = () => inPages(app, "document.title").catch(() => [])
  await expect.poll(shownTitles).toContain("Alpha")
  expect(readdirSync(downloads).sort()).toEqual([
    "linked.bin",
    "new.slow.bin",
    "notes.bin",
    "typed.bin",
  ])
})

/** Where `window` saves its downloads: a folder of its own. */
async function downloadsOf({ app, dir }: Window): Promise<string> {
  const downloads = join(dir, "downloads")
  mkdirSync(downloads)
  await app.evaluate(
    ({ app }, path) => app.setPath("downloads", path),
    downloads
  )
  return downloads
}

/** A local file's address typed in a new browser's tab, whose address is
 * `bar`: the file's, which it writes in the window's folder. */
async function typeLocalFile({ dir }: Window, bar: Locator): Promise<void> {
  const file = join(dir, "conf.toml")
  writeFileSync(file, "x = 1\n")
  await bar.fill(`file://${file}`)
  await bar.press("Enter")
}

test("half-typed text in the address waits while the Person is in another window, in its tab alone and only while the address keeps the focus (#3623)", async () => {
  const address = await serve({
    "/": '<title>Alpha</title><a id="beta" href="/beta" target="_blank">Beta</a>',
    "/beta": "<title>Beta</title>",
  })
  window = await startWindow()
  const { app, page } = window
  const { composer } = await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  const tab = (name: string) =>
    page
      .getByRole("tablist", { name: "Tabs" })
      .getByRole("tab", { name, exact: true })
  await expect(tab("Alpha")).toHaveAttribute("aria-selected", "true")
  await inPages(app, 'document.getElementById("beta").click()')
  await expect(tab("Beta")).toHaveAttribute("aria-selected", "true")
  const site = address.replace("http://", "")
  await expect(bar).toHaveValue(site)
  // As in a real switch: main's window loses the focus, and its page with it.
  await asItIs(page)
  const away = async () => {
    await app.evaluate(({ BrowserWindow }) =>
      BrowserWindow.getAllWindows()[0]!.blur()
    )
    await expect.poll(() => page.evaluate("document.hasFocus()")).toBe(false)
  }
  const back = async () => {
    await app.evaluate(({ BrowserWindow }) =>
      BrowserWindow.getAllWindows()[0]!.focus()
    )
    // Its page has the focus, or the tab's page in it.
    await expect
      .poll(() =>
        app.evaluate(({ BrowserWindow }) =>
          BrowserWindow.getAllWindows()[0]!.isFocused()
        )
      )
      .toBe(true)
  }
  const half = async () => {
    await bar.click()
    await bar.fill("half typed")
    await bar.press("ArrowLeft")
  }
  const halfAndAway = async () => {
    await half()
    await away()
  }
  const caret = () =>
    bar.evaluate((input: HTMLInputElement) => [
      input.selectionStart,
      input.selectionEnd,
    ])

  // Away and back: the text and its caret are as they were.
  await halfAndAway()
  await expect(bar).toHaveValue("half typed")
  await back()
  await expect(bar).toBeFocused()
  await expect(bar).toHaveValue("half typed")
  expect(await caret()).toEqual([9, 9])

  // The focus went elsewhere meanwhile: the address is its page's.
  await away()
  await composer.evaluate((element: HTMLElement) => element.focus())
  await back()
  await expect(bar).toHaveValue(site)

  // Another tab shows meanwhile: what was typed is not its address.
  await halfAndAway()
  await tab("Alpha").evaluate((element: HTMLElement) => element.click())
  await expect(tab("Alpha")).toHaveAttribute("aria-selected", "true")
  await expect(bar).toHaveValue(site)
  await back()
  await expect(bar).toHaveValue(site)
  await tab("Beta").click()
  await expect(tab("Beta")).toHaveAttribute("aria-selected", "true")
  await expect(bar).toHaveValue(site)

  // A focus that leaves the address in the window drops it, as before.
  await half()
  await composer.click()
  await expect(bar).toHaveValue(site)

  // So does a click in the tab's page, from the address or from away.
  const pressPage = async () => {
    // Beta's, made last.
    const at = (await page.locator("webview").last().boundingBox())!
    await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2)
  }
  await half()
  await pressPage()
  await expect(bar).toHaveValue(site)
  await halfAndAway()
  await pressPage()
  await back()
  await expect(bar).toHaveValue(site)

  // A click that comes back to the text puts the caret in it, and selects
  // none of it.
  await halfAndAway()
  await bar.click()
  await back()
  await expect(bar).toHaveValue("half typed")
  const [start, end] = await caret()
  expect(start).toBe(end)
})

for (const late of [false, true])
  test(`a local file typed in the Person's own tab opens in Files beside it, and is not saved (#2763)${late ? ", in a tab that learns its ID late (#3725)" : ""}`, async () => {
    window = await startWindow()
    const downloads = await downloadsOf(window)
    await cardTask(window, "start")
    if (late) await attachLate(window.page)
    await typeLocalFile(window, await openBrowser(window.page))
    await expect(
      window.page.getByRole("region", { name: "conf.toml" }).getByText("x = 1")
    ).toBeVisible()
    if (late) expect(await missed(window.page)).toBe(1)
    // A download would have begun by now.
    await window.page.waitForTimeout(1000)
    expect(readdirSync(downloads)).toEqual([])
  })

test("a local file typed before No Project's Task is made is saved, and nothing says the Project is not there (#3477)", async () => {
  // The first run's Arc has a draft and no Task: its Task, and the
  // Project "Arc" it lives in, are made as the draft is sent. A browser
  // beside it, before and after.
  window = await startWindow()
  const { page } = window
  const projects = (): string[] =>
    JSON.parse(window.banda("call", "projects.list")).ok.map(
      (project: { name: string }) => project.name
    )
  expect(projects()).not.toContain("Arc")
  const downloads = await downloadsOf(window)
  await typeLocalFile(window, await browserByArc(page))
  await expect.poll(() => existsSync(join(downloads, "conf.toml"))).toBe(true)
  // A refusal would have come by now.
  await page.waitForTimeout(1000)
  await expect(page.getByText("There is no such Project")).toHaveCount(0)
  expect(projects()).not.toContain("Arc")
})

test("tabs on top keep their titles in a narrow tile: the address gives way first, and the rest scroll or are listed (#291)", async () => {
  const names = ["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta"]
  const address = await serve(
    Object.fromEntries(
      names.map((name) => [`/${name}`, `<title>${name} page</title>`])
    )
  )
  // Tabs on top, as browser.toml says; the default is a row of their own.
  window = await startWindow({
    files: { "config/browser.toml": 'tabs = "top"\n' },
  })
  const { page } = window
  await cardTask(window, "start")
  // A window of 1440 px: the browser beside the Task is a tile of some
  // 560 px, as the mock drew it.
  await sized(window, 1440)
  const bar = await openBrowser(page)
  const tabs = page.getByRole("tablist", { name: "Tabs" })
  const tab = (name: string) =>
    tabs.getByRole("tab", { name: `${name} page`, exact: true })
  for (const [at, name] of names.entries()) {
    if (at > 0)
      await page.getByRole("button", { name: "New tab", exact: true }).click()
    await bar.fill(`${address}/${name}`)
    await bar.press("Enter")
    await expect(tab(name)).toHaveAttribute("aria-selected", "true")
  }
  const inView = (name: string) =>
    tabs.evaluate((list, label) => {
      const one = [...list.children].find(
        (each) => each.getAttribute("aria-label") === label
      )
      if (!one) return false
      // Whole, and not under the 16 px fade at an edge the row can
      // scroll past.
      const row = list.getBoundingClientRect()
      const { scrollLeft, scrollWidth, clientWidth } = list
      const from = row.left + (scrollLeft > 0 ? 16 : 0)
      const to =
        row.right - (scrollLeft + clientWidth < scrollWidth - 1 ? 16 : 0)
      const { left, right } = one.getBoundingClientRect()
      return left >= from - 1 && right <= to + 1
    }, `${name} page`)

  // Each tab keeps about 112 px, some seven letters of its title; the
  // address gave its room first.
  for (const name of names)
    expect((await tab(name).boundingBox())!.width).toBeGreaterThanOrEqual(111)
  expect((await bar.boundingBox())!.width).toBeLessThan(120)
  // A click into the address gives it room back, to read it whole.
  const wide = async () => (await bar.boundingBox())!.width
  await bar.click()
  await expect.poll(wide).toBeGreaterThan(140)
  await page.screenshot({ path: "test-results/browser-tabs-address.png" })
  await bar.press("Escape")
  // The pointer goes, and with it what the address shows under it.
  await page.mouse.move(0, 450)
  await expect.poll(wide).toBeLessThan(120)
  // The shown tab is in view; the ones that are not are counted, and
  // listed under the count.
  await expect.poll(() => inView("Zeta")).toBe(true)
  // Counted once the row has settled, with `+N` in its place.
  let out: string[] = []
  const more = () =>
    page.getByRole("button", { name: `${out.length} more tabs` })
  await expect
    .poll(async () => {
      out = []
      for (const name of names) if (!(await inView(name))) out.push(name)
      return out.length > 0 && (await more().count()) === 1
    })
    .toBe(true)
  await page.screenshot({ path: "test-results/browser-tabs-narrow.png" })
  await more().click()
  const listed = page.getByRole("menuitem")
  await expect(listed).toHaveText(out.map((name) => `${name} page`))
  await page.screenshot({ path: "test-results/browser-tabs-more.png" })
  // One picked from the list shows, and comes into view.
  await listed.first().click()
  await expect(tab(out[0]!)).toHaveAttribute("aria-selected", "true")
  await expect.poll(() => inView(out[0]!)).toBe(true)

  // The wheel scrolls the row sideways.
  const scrolled = () => tabs.evaluate((list) => list.scrollLeft)
  const was = await scrolled()
  await tabs.hover()
  await page.mouse.wheel(0, was > 0 ? -400 : 400)
  await expect.poll(scrolled).not.toBe(was)
})

test("the Banda menu opens an address in a browser, and a file of the focused Project in Files", async () => {
  const address = await serve({ "/": "<title>Alpha</title>" })
  window = await startWindow()
  const { app, page, dir } = window
  await cardTask(window, "start")
  // A file of the Project's, there before the menu first lists the files:
  // the engine keeps a listing a few seconds.
  const project = join(dir, "root", "Work")
  mkdirSync(join(project, "notes"), { recursive: true })
  writeFileSync(join(project, "notes", "plan.html"), "<title>The plan</title>")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  // An address typed opens, after New Thread with the words.
  const site = address.replace("http://", "")
  await bandaMenu(page)
  await search.fill(site)
  await expect(menu.getByRole("option")).toHaveText([
    new RegExp(`New Task: “${site}”`),
    `Open ${site}`,
  ])
  await search.press("ArrowDown")
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()

  // Words would search the web. The page has the keys now, and Alt+Space
  // is Banda's there too.
  await pressInPage(app, "Space", ["alt"])
  await search.fill("two words")
  await expect(
    menu.getByRole("option", { name: "Search the web: “two words”" })
  ).toBeVisible()

  // The focused Project's files, as @ finds them; Enter opens one in
  // Files, as its source, not as a page (ADR 0073, decision 11).
  await search.fill("plan.ht")
  const files = menu.getByRole("group", { name: "Files" })
  await expect(files.getByRole("option")).toHaveText(/plan\.html\s*notes/)
  await page.screenshot({ path: "test-results/28-banda-menu-files.png" })
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByRole("region", { name: "plan.html" })).toBeVisible()
})

test("the blocker drops what its lists name, and browser.toml turns it off", async () => {
  const address = await serve({
    "/": '<title>Ads</title><p class="banda-ad">An ad</p><script src="/banda-ad.js"></script>',
    "/banda-ad.js": "document.title = 'Shown'",
  })
  window = await startWindow()
  const { app, page, dir } = window
  await cardTask(window, "hello")
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  // The script is dropped and the ad hidden: the startWindow's lists name both.
  const loaded = "document.readyState === 'complete' && document.title"
  await expect.poll(() => inPages(app, loaded)).toEqual(["Ads"])
  const shown = "getComputedStyle(document.querySelector('.banda-ad')).display"
  await expect.poll(() => inPages(app, shown)).toEqual(["none"])
  writeFileSync(join(dir, "config/browser.toml"), "blocker = false\n")
  await expect
    .poll(async () => {
      await inPages(app, "location.reload()")
      return inPages(app, loaded)
    })
    .toEqual(["Shown"])
  expect(await inPages(app, shown)).toEqual(["block"])
})

test("browser.toml keeps the spelling off before anything is checked, though it does not read, and turns it on and off", async () => {
  const file = "config/browser.toml"
  // Off, and wrong further on: nothing of it is read as the engine starts.
  window = await startWindow({
    files: { [file]: "spelling = false\n[agents\n" },
  })
  const { app, page, dir } = window
  // The window's own page and the browser's pages: a language to check is
  // what Chromium fetches a dictionary for.
  const checks = () =>
    app.evaluate(({ session }) =>
      [session.defaultSession, session.fromPartition("persist:browser")].map(
        (one) =>
          one.isSpellCheckerEnabled() ||
          one.getSpellCheckerLanguages().length > 0
      )
    )
  expect(await checks()).toEqual([false, false])
  for (const on of [true, false]) {
    writeFileSync(join(dir, file), `spelling = ${on}\n`)
    await expect.poll(checks).toEqual([on, on])
  }
  // The row says where the dictionary comes from, on Linux alone.
  await cardTask(window, "hello")
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Browser")
  const row = settings.locator('[data-key="spelling"]')
  await expect(row).toContainText("Check spelling")
  const source = row.getByText("comes from Google")
  await expect(source).toHaveCount(process.platform === "linux" ? 1 : 0)
})

test("an Agent sees no tab of the window's until the Person lends it one, and opens no browser there", async () => {
  const address = await serve({
    "/sign-in":
      "<title>Signed in</title><script>document.cookie = 'who=person; path=/'</script>",
  })
  window = await startWindow()
  const { app, page } = window
  await cardTask(window, "hello")
  const tabs = () => agentAnswers(window, "browser_tabs", {})
  expect(await tabs()).toEqual([])

  // The Person signs in, in a tab of theirs: the Agent does not see it.
  const bar = await openBrowser(page)
  await bar.fill(`${address}/sign-in`)
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Signed in" })).toBeVisible()
  expect(await tabs()).toEqual([])
  const [persons] = await app.evaluate(({ webContents }) =>
    webContents
      .getAllWebContents()
      .filter((contents) => contents.getType() === "webview")
      .map((contents) => contents.id)
  )
  // Named, it is refused as a tab there is not.
  for (const [name, args] of [
    ["browser_snapshot", { tab: persons }],
    ["browser_navigate", { tab: persons, to: "reload" }],
    ["browser_handoff", { tab: persons, why: "Sign in" }],
  ] as const) {
    const refused = await agentCalls(window, name, args)
    expect(refused.isError, name).toBe(true)
    expect(refused.content[0]!.text).toContain(
      `There is no tab ${persons}: browser_tabs lists them.`
    )
  }

  // A browser's args show it none of the Person's tabs.
  const panes = await agentAnswers(window, "panes", {})
  expect(JSON.stringify(panes)).not.toContain("sign-in")
  expect(JSON.stringify(panes)).not.toContain("Signed in")

  // It opens no browser Pane, at an address or with none: its tabs open
  // on the machine, with `browser_open`. No page loaded for it here.
  const pane = await agentCalls(window, "open_pane", {
    kind: "browser.browser",
    args: { url: `${address}/sign-in` },
  })
  expect(pane.isError).toBe(true)
  expect(pane.content[0]!.text).toContain(
    "An Agent opens no browser Pane: open the page with browser_open"
  )
  expect(await inPages(app, "document.title")).toEqual(["Signed in"])
})

test("the Person lends a tab of theirs to a Thread, which drives it until the lend ends", async () => {
  const address = await serve({
    "/sign-in":
      "<title>Signed in</title><script>document.cookie = 'who=person; path=/'</script>" +
      "<button onclick=\"document.querySelector('output').value = document.cookie\">Go</button><output></output>",
  })
  window = await startWindow({ files: FREE })
  const { app, page } = window
  const { card: task } = await cardTask(window, "hello")
  const tabs = () => agentAnswers(window, "browser_tabs", {})

  // The Person's own tab: no Agent sees it.
  const bar = await openBrowser(page)
  await bar.fill(`${address}/sign-in`)
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Signed in" })).toBeVisible()
  expect(await tabs()).toEqual([])

  // The mark at the address's end lists the Project's Threads, and the
  // Person lends the tab to one.
  const lend = page.getByRole("button", { name: "Lend this tab to a Task" })
  const picker = page.getByRole("menu")
  const pick = async () => {
    await expect(picker).toContainText("Lend this tab to a Task in Work")
    await expect(picker).toContainText(
      "It sees and drives only this tab, until you take it back."
    )
    await picker.getByRole("menuitem", { name: /hello/ }).click()
  }
  await lend.click()
  await pick()
  const chip = page.getByRole("button", { name: "Lent to hello" })
  await expect(chip).toBeVisible()
  await expect(lend).toHaveCount(0)
  // The tab wears the Thread's mark, in the browser's own row: the
  // card's names the Pane too.
  await expect(
    page
      .getByRole("tablist", { name: "Tabs" })
      .getByRole("tab", { name: "Signed in" })
  ).toHaveAttribute("data-tip", "Signed in · lent to hello")

  // The Thread says so, quoting the page's title, and its Agent sees and
  // drives the tab, signed in as the Person.
  await expect(
    task.getByText("You lent this Task a tab · “Signed in”")
  ).toBeVisible()
  const [lent] = await tabs()
  expect(lent).toMatchObject({
    url: `${address}/sign-in`,
    title: "Signed in",
    lent: true,
  })
  const read = await agentSays(window, "browser_snapshot", { tab: lent.id })
  const go = /button "Go" \[ref=(e\d+)\]/.exec(read)?.[1]
  await agentSays(window, "browser_act", {
    tab: lent.id,
    action: "click",
    ref: go,
  })
  expect(
    await agentSays(window, "browser_snapshot", { tab: lent.id })
  ).toContain("who=person")
  // Its press of the lend key, one of Banda's, is refused: it neither
  // takes the tab back nor opens the picker.
  const lendKey = await agentCalls(window, "browser_act", {
    tab: lent.id,
    action: "press",
    key: "Alt+Shift+L",
  })
  expect(lendKey.isError).toBe(true)
  expect(lendKey.content[0]!.text).toContain(
    "Alt+Shift+L is one of Banda's keys, which only the Person presses."
  )
  expect(await tabs()).toMatchObject([{ id: lent.id, lent: true }])
  await expect(chip).toBeVisible()
  await expect(picker).toHaveCount(0)

  // The chip's card takes it back: the Agent reaches it no more, and a
  // wait it began there ends at once.
  const waiting = agentCalls(window, "browser_wait_for", {
    tab: lent.id,
    text: "Never on this page",
  })
  await expect(
    page.getByRole("status", { name: "hello drives this tab" })
  ).toContainText('· Waiting for "Never on this page"')
  const began = Date.now()
  await chip.click()
  const card = page
    .getByRole("dialog")
    .filter({ hasText: "This Task sees and drives this tab." })
  await expect(card).toContainText(
    "The lend ends when you take it back, close the tab, or its session ends."
  )
  await card.getByRole("button", { name: "Take back" }).click()
  await expect(chip).toHaveCount(0)
  const waited = await waiting
  expect(Date.now() - began).toBeLessThan(15_000)
  expect(waited.isError).toBe(true)
  expect(waited.content[0]!.text).toContain(`There is no tab ${lent.id}`)
  await expect(
    task.getByText("You took the tab back · “Signed in”")
  ).toBeVisible()
  expect(await tabs()).toEqual([])
  const refused = await agentCalls(window, "browser_snapshot", { tab: lent.id })
  expect(refused.isError).toBe(true)
  expect(refused.content[0]!.text).toContain(`There is no tab ${lent.id}`)

  // Alt+Shift+L, from the page, opens the picker with its first Thread
  // ready for Enter, and takes the tab back.
  await pressInPage(app, "L", ["alt", "shift"])
  await expect(picker).toContainText("Lend this tab to a Task in Work")
  await expect(picker.getByRole("menuitem", { name: /hello/ })).toBeFocused()
  await page.keyboard.press("Enter")
  await expect(chip).toBeVisible()
  await pressInPage(app, "L", ["alt", "shift"])
  await expect(chip).toHaveCount(0)
  await expect(
    task.getByText("You took the tab back · “Signed in”")
  ).toHaveCount(2)

  // Lent again, the lend ends as its tab closes.
  await lend.click()
  await pick()
  await expect(chip).toBeVisible()
  await page
    .getByRole("button", { name: "Close Signed in", description: /^Close tab/ })
    .click()
  await expect(
    task.getByText("The tab you lent closed. This Task no longer sees it")
  ).toBeVisible()
  expect(await tabs()).toEqual([])
})

test("an Agent reads a tab's tree with refs and new errors, until the Person stops it there", async () => {
  const address = await serve({ "/": "<title>Read</title><button>Go</button>" })
  window = await startWindow()
  const { app, page } = window
  await cardTask(window, "hello")
  const id = await lentTab(window, `${address}/`)
  // The browser's tile by its page's title alone: "Thread with Fake AI"
  // has "read" in it too.
  await expect(
    page.getByRole("region", { name: "Read", exact: true })
  ).toBeVisible()
  const snapshot = () => agentSays(window, "browser_snapshot", { tab: id })

  // The tree comes as text, with the page's address and title, and refs.
  const first = await snapshot()
  expect(first).toContain(`Page: ${address}/\nTitle: Read\n`)
  expect(first).toMatch(/button "Go" \[ref=e\d+\]/)
  expect(first).not.toContain("errors since")
  // Banda holds the tab while it reads it, and says so.
  const tabs = page.getByRole("tablist", { name: "Tabs" })
  const stop = tabs.getByRole("button", { name: "Stop the Agent in Read" })
  await expect(stop).toBeVisible()

  // An error the page logs comes with the next snapshot, once.
  await inPages(app, 'console.error("nope")')
  await expect
    .poll(snapshot)
    .toContain("errors since the last snapshot:\n- nope")
  expect(await snapshot()).not.toContain("- nope")

  // The Person stops the Agent there: its Thread waits until they let it
  // drive again, and its call there is refused meanwhile. Once it called,
  // its row asks the Person, as for a Question.
  await stop.click()
  await expect(stop).toBeHidden()
  const stopped = page.getByRole("status", {
    name: "hello is stopped in this tab",
  })
  await expect(stopped).toContainText("Stopped hello")
  const row = page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /hello/ })
  await expect(row).not.toContainText("Stopped on a tab")
  const refused = await agentCalls(window, "browser_snapshot", { tab: id })
  expect(refused.isError).toBe(true)
  expect(refused.content[0]!.text).toContain(
    `The Person stopped you on tab ${id}.`
  )
  await expect(row).toHaveAccessibleName(/^hello, Asks, /)
  await expect(
    row.getByText("Stopped on a tab: let it drive again there", { exact: true })
  ).toBeVisible()

  // Let drive again, it reads the tab once more, and its row is calm.
  await stopped.getByRole("button", { name: "Let drive again" }).click()
  await expect(stopped).toHaveCount(0)
  await expect(row).not.toContainText("Stopped on a tab")
  expect(await snapshot()).toMatch(/button "Go" \[ref=e\d+\]/)

  // A tab there is not is refused, and says where the tabs are.
  const none = await agentCalls(window, "browser_snapshot", { tab: 999999 })
  expect(none.isError).toBe(true)
  expect(none.content[0]!.text).toContain("browser_tabs lists them")
})

test("an Agent hands a tab to the Person, who hands it back, and its Thread carries on", async () => {
  const address = await serve({
    "/": "<title>Sign in</title><button>Go</button>",
  })
  window = await startWindow()
  const { page } = window
  const { card: task } = await cardTask(window, "hello")
  const tab = await lentTab(window, `${address}/`)

  // The tab asks the Person at once, and its Thread's row with it.
  const why = "Place the order"
  expect(await agentSays(window, "browser_handoff", { tab, why })).toBe(
    `Handed tab ${tab} to your Person. End your turn now: their message says when they are done, and you carry on then.`
  )
  const card = page.getByRole("status", {
    name: "hello handed this tab to you",
  })
  await expect(card).toContainText(`Your turn. ${why}.`)
  await expect(card).toContainText("hello waits until you hand back the tab.")
  // The card stays at the foot, clear of the window's top-right toast.
  const bounds = await card.boundingBox()
  expect(bounds!.y).toBeGreaterThan(
    (await page.evaluate(() => innerHeight)) / 2
  )
  for (const toast of await page.locator("[data-sonner-toast]").all()) {
    const notice = await toast.boundingBox()
    if (notice) expect(bounds!.y).toBeGreaterThan(notice.y + notice.height)
  }
  const row = page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /hello/ })
  await expect(row).toHaveAccessibleName(/^hello, Asks, /)
  await expect(
    row.getByText(`Your turn in a tab: ${why}`, { exact: true })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/browser-handoff.png" })
  // Meanwhile the tab is the Person's.
  const refused = await agentCalls(window, "browser_snapshot", { tab })
  expect(refused.isError).toBe(true)
  expect(refused.content[0]!.text).toContain(
    `You handed tab ${tab} to the Person: "${why}".`
  )

  // Done hands it back, and says so in the Thread, as the Person's
  // message, which starts its next turn.
  await card.getByRole("button", { name: "Done — hand back" }).click()
  await expect(card).toHaveCount(0)
  // The Agent reads the lend's line before it, so its echo has the
  // message as a paragraph of its own.
  await expect(
    task.locator("[data-slot=markdown] p", {
      hasText: `Done: ${why}. Carry on.`,
    })
  ).toBeVisible()
  await expect(row).not.toContainText("Your turn in a tab")
  expect(await agentSays(window, "browser_snapshot", { tab })).toContain(
    "Title: Sign in"
  )
})

test("an Agent asks the Person before it uses a new site: once, always or never", async () => {
  const address = await serve({
    "/": "<title>Sign in</title><button>Go</button>",
  })
  // *.localhost is this computer too, yet not localhost, which never asks.
  const on = (name: string) => address.replace("127.0.0.1", `${name}.localhost`)
  window = await startWindow()
  const { page, dir } = window
  const { card: task } = await cardTask(window, "hello")
  const row = page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /hello/ })
  /** The Person lends a tab on the site `name`, which needs no yes, and
   * the Agent reads it, which does: its Task asks the Person, of their
   * own tab (#2573, B2), and the Task's row with it. */
  const asking = async (name: string) => {
    const tab = await lentTab(window, `${on(name)}/`)
    const refused = await agentCalls(window, "browser_snapshot", { tab })
    expect(refused.isError).toBe(true)
    expect(refused.content[0]!.text).toContain(
      `Tab ${tab} is on ${name}.localhost, which you may not use yet: Banda asked your Person in your Task.`
    )
    const question = task.getByRole("group", {
      name: `Let this Task use ${name}.localhost in your tab?`,
    })
    await expect(question).toBeVisible()
    await expect(question).toContainText("Your tab is signed in as you.")
    await expect(row).toContainText(`Let this Task use ${name}.localhost`)
    return { tab, question }
  }

  /** The pill on the lent tab, which shows the Task's same Question
   * (#3027). */
  const pill = (name: string) =>
    page.getByRole("status", {
      name: new RegExp(`asks to use ${name}\\.localhost$`),
    })

  // Once lets this Thread, and says so in it as the Person's message.
  // Answered on the tab's pill, the Task's Question closes too.
  const first = await asking("once")
  await expect(pill("once")).toBeVisible()
  await page.screenshot({ path: "test-results/browser-site.png" })
  await pill("once").getByRole("button", { name: "Once" }).click()
  await expect(first.question).toHaveCount(0)
  await expect(pill("once")).toHaveCount(0)
  // Its echo, the reply, has the message as a paragraph of its own: the
  // Person's message has it too.
  await expect(
    task.locator("[data-slot=markdown] p", {
      hasText: "once.localhost: allowed once. Carry on.",
    })
  ).toBeVisible()
  await expect(row).not.toContainText("Let this Task use")
  expect(
    await agentSays(window, "browser_snapshot", { tab: first.tab })
  ).toContain("Title: Sign in")

  // Always and Deny are for every Agent, in browser.toml.
  const file = join(dir, "config/browser.toml")
  // Answered in the Task, the pill goes too.
  const second = await asking("always")
  await expect(pill("always")).toBeVisible()
  await second.question.getByRole("button", { name: "Always" }).click()
  await expect(pill("always")).toHaveCount(0)
  await expect(
    task.locator("[data-slot=markdown] p", {
      hasText: "always.localhost: always allowed. Carry on.",
    })
  ).toBeVisible()
  await expect
    .poll(() => textOf(file))
    .toMatch(/^"always.localhost" = "allow"$/m)
  const third = await asking("deny")
  await third.question.getByRole("button", { name: "Deny" }).click()
  await expect(
    task.locator("[data-slot=markdown] p", {
      hasText: "deny.localhost: denied. Carry on without it.",
    })
  ).toBeVisible()
  await expect.poll(() => textOf(file)).toMatch(/^"deny.localhost" = "deny"$/m)
  // A denied site refuses, and asks nothing.
  const denied = await agentCalls(window, "browser_snapshot", {
    tab: third.tab,
  })
  expect(denied.content[0]!.text).toContain(
    "The Person lets no Agent use deny.localhost."
  )
  await expect(third.question).toHaveCount(0)
  // Nor may an Agent take another tab of the Person's there.
  const gone = await agentCalls(window, "browser_navigate", {
    tab: first.tab,
    to: `${on("deny")}/`,
  })
  expect(gone.isError).toBe(true)
  expect(gone.content[0]!.text).toContain(
    "The Person lets no Agent use deny.localhost."
  )
  expect(
    await agentSays(window, "browser_snapshot", { tab: first.tab })
  ).toContain("once.localhost")

  // Settings shows them; a line changes, or ↶ takes it out.
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await settings.getByRole("button", { name: "Browser" }).click()
  const sites = settings.getByRole("radiogroup", { name: /for Agents$/ })
  await expect(sites).toHaveCount(2)
  await page.screenshot({ path: "test-results/browser-sites-settings.png" })
  await settings
    .getByRole("radiogroup", { name: "deny.localhost for Agents" })
    .getByRole("radio", { name: "allow" })
    .click()
  await expect.poll(() => textOf(file)).toMatch(/^"deny.localhost" = "allow"$/m)
  await settings
    .getByRole("button", { name: 'Reset agents.sites."always.localhost"' })
    .click()
  await expect(sites).toHaveCount(1)
  expect(textOf(file)).not.toContain("always.localhost")
})

test("an Agent's address on a site with no rule loads in a lent tab once the Person allows it", async () => {
  const address = await serve({
    "/": "<title>Inbox</title><p>Mail",
    "/sent": "<title>Sent</title><p>Mail",
    "/order": "<title>Order</title><p>Order 1042",
  })
  const on = (name: string) => address.replace("127.0.0.1", `${name}.localhost`)
  window = await startWindow()
  const { page } = window
  const { card: task } = await cardTask(window, "hello")
  const tab = await lentTab(window, `${address}/`)
  const goes = async (name: string) => {
    expect(
      await agentSays(window, "browser_navigate", {
        tab,
        to: `${on(name)}/order`,
      })
    ).toContain(`Tab ${tab} stays where it is: `)
    const question = task.getByRole("group", {
      name: `Let this Task open ${name}.localhost in your tab?`,
    })
    await expect(question).toContainText(
      `Once you allow it, the tab goes to ${on(name)}/order, signed in as you. Nothing loads before.`
    )
    const pill = page.getByRole("status", {
      name: new RegExp(`asks to open ${name}\\.localhost$`),
    })
    await expect(pill).toContainText(`open ${name}.localhost here?`)
    return { question, pill }
  }

  // The page stays the Person's until their yes, and then goes there.
  const shop = await goes("shop")
  await expect(page.getByRole("region", { name: "Inbox" })).toBeVisible()
  await page.screenshot({ path: "test-results/browser-asks-ahead.png" })
  await shop.pill.getByRole("button", { name: "Once" }).click()
  await expect(page.getByRole("region", { name: "Order" })).toBeVisible()
  await expect(shop.pill).toHaveCount(0)
  // Banda took it there, in no turn of the Agent's: none drives it since.
  await expect(
    page.getByRole("status", { name: "hello drives this tab" })
  ).toHaveCount(0)
  await expect(
    task.locator("[data-slot=markdown] p", {
      hasText: `shop.localhost: allowed once. Carry on. Tab ${tab} is on ${on("shop")}/order now.`,
    })
  ).toBeVisible()

  // Where they went on in the tab, the pill goes, and their yes in the
  // Task takes the page from them no more.
  const bank = await goes("bank")
  const bar = addressBar(page)
  await bar.fill(`${address}/sent`)
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Sent" })).toBeVisible()
  await expect(bank.pill).toHaveCount(0)
  await bank.question.getByRole("button", { name: "Once" }).click()
  await expect(
    task.locator("[data-slot=markdown] p", {
      hasText: `Tab ${tab} did not load it: The tab went to another address while your Person was asked.`,
    })
  ).toBeVisible()
  await expect(page.getByRole("region", { name: "Sent" })).toBeVisible()
})

test("a page Google refuses to sign in to opens in the external browser, never its sign-in", async () => {
  window = await startWindow()
  const { app, page } = window
  await cardTask(window, "start")
  // Stands in for both sites, and for the system's browser.
  await app.evaluate(({ session, shell, Menu }) => {
    const kept = globalThis as unknown as { outside: string[] }
    kept.outside = []
    shell.openExternal = async (url) => {
      kept.outside.push(url)
    }
    Menu.prototype.popup = function () {
      this.items.find((item) => /External/.test(item.label))?.click()
    }
    session
      .fromPartition("persist:browser")
      .protocol.handle("https", async ({ url }) => {
        // As slow as a site: a page that swaps between a key's press and
        // its lift never answers the lift, and `press` waits for it.
        await new Promise((done) => setTimeout(done, 150))
        const { host, pathname } = new URL(url)
        const signIn = "https://accounts.google.com/v3/signin/"
        if (host === "play.google.com")
          return Response.redirect(`${signIn}identifier?continue=${url}&t=1`)
        const type = { headers: { "content-type": "text/html;charset=utf-8" } }
        return pathname.endsWith("/rejected")
          ? new Response("<title>Couldn’t sign you in</title>", type)
          : new Response(
              `<title>Sign in</title><a href="${signIn}rejected?rrk=46">Next</a>`,
              type
            )
      })
  })
  const outside = () =>
    app.evaluate(() => (globalThis as unknown as { outside: string[] }).outside)
  const line = page.getByRole("group", { name: "Google sign-in" })
  const bar = await openBrowser(page)
  await bar.fill("https://play.google.com/console")
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Sign in" })).toBeVisible()
  await expect(line).toHaveCount(0)

  await inPages(app, "document.querySelector('a').click()")
  await expect(line).toContainText(
    "Google does not sign you in here. Go to play.google.com in your external browser."
  )
  await page.screenshot({ path: "test-results/browser-refused.png" })
  await line.getByRole("button", { name: "Open" }).click()
  await expect.poll(outside).toEqual(["https://play.google.com/console"])

  // The page's menu opens the same.
  await app.evaluate(({ webContents }) => {
    const at = webContents.getAllWebContents()
    const tab = at.find((contents) => contents.getType() === "webview")!
    for (const type of ["mouseDown", "mouseUp"] as const)
      tab.sendInputEvent({ type, x: 20, y: 90, button: "right", clickCount: 1 })
  })
  await expect
    .poll(outside)
    .toEqual(Array(2).fill("https://play.google.com/console"))

  // The line goes with Google's page, for one that does not open too, and
  // is back with it.
  await bar.fill("http://127.0.0.1:1/")
  await bar.press("Enter")
  await expect(bar).toHaveValue("127.0.0.1:1")
  await expect(line).toHaveCount(0)
  await page.getByRole("button", { name: "Back", exact: true }).click()
  await expect(line).toContainText("Go to play.google.com")

  // A sign-in the Person opens themselves goes nowhere else.
  await bar.fill("https://accounts.google.com/v3/signin/rejected?rrk=1")
  await bar.press("Enter")
  await expect(line).toHaveCount(0)
})

test("an Agent takes a tab to an address, back, forward and again", async () => {
  const address = await serve({
    "/": "<title>First</title>",
    "/second": "<title>Second</title>",
  })
  window = await startWindow()
  const { page } = window
  await cardTask(window, "hello")
  const id = await lentTab(window, `${address}/`)
  await expect(page.getByRole("region", { name: "First" })).toBeVisible()

  const go = (to: string) =>
    agentSays(window, "browser_navigate", { tab: id, to })
  const second = `Tab ${id} shows ${address}/second, titled "Second".`
  expect(await go(`${address}/second`)).toBe(`Went to the address. ${second}`)
  await expect(page.getByRole("region", { name: "Second" })).toBeVisible()
  expect(await go("back")).toBe(
    `Went back. Tab ${id} shows ${address}/, titled "First".`
  )
  expect(await go("forward")).toBe(`Went forward. ${second}`)
  expect(await go("reload")).toBe(`Reloaded. ${second}`)

  // Where there is nowhere to go, nothing is done, and it says so.
  const further = await agentCalls(window, "browser_navigate", {
    tab: id,
    to: "forward",
  })
  expect(further.isError).toBe(true)
  expect(further.content[0]!.text).toBe(
    `Refused (conflict): Tab ${id} has nowhere to go forward. Nothing was done.`
  )
  // The Person's files are not the Agent's to go to.
  const file = await agentCalls(window, "browser_navigate", {
    tab: id,
    to: "file:///etc/hostname",
  })
  expect(file.isError).toBe(true)
  expect(file.content[0]!.text).toContain("http:// or https://")
})

test("a Thread's tab glows and its pill says the Thread and its step, until the Person stops it or the turn ends", async () => {
  const address = await serve({
    "/": `<title>Form</title><button onclick="out.textContent = 'Hi'">Greet</button><p id="out"></p>`,
  })
  window = await startWindow()
  const { page } = window
  const { card: task, composer } = await cardTask(window, "wait here")
  await expect(task.getByText("Waiting.")).toBeVisible()

  // The pill names the Thread and the step it takes.
  const tab = await lentTab(window, `${address}/`, /wait here/)
  const pill = page.getByRole("status", { name: "wait here drives this tab" })
  const tree = await agentSays(window, "browser_snapshot", { tab })
  await expect(pill).toContainText("· Reading the page")
  const greet = /button "Greet" \[ref=(e\d+)\]/.exec(tree)![1]
  await agentSays(window, "browser_act", { tab, action: "click", ref: greet })
  await expect(pill).toContainText('· Clicking "Greet"')
  // Its cursor, labelled with the Thread, went where it clicked.
  const cursor = page.locator('[data-cursor="wait here"]')
  await expect(cursor).toContainText("wait here")
  await expect(cursor).not.toHaveCSS("transform", "none")

  // Its title goes to the Thread.
  await addressBar(page).focus()
  await pill.getByRole("button", { name: "wait here", exact: true }).click()
  await expect(composer).toBeFocused()

  // Its Stop ends that Thread's drive there, until the Person lets it
  // drive again.
  await pill.getByRole("button", { name: "Stop wait here in this tab" }).click()
  await expect(pill).toHaveCount(0)
  const stopped = page.getByRole("status", {
    name: "wait here is stopped in this tab",
  })
  await stopped.getByRole("button", { name: "Let drive again" }).click()
  await expect(stopped).toHaveCount(0)
  await agentSays(window, "browser_snapshot", { tab })
  await expect(pill).toBeVisible()

  // The turn's end ends it too.
  await task.getByRole("button", { name: "Stop", exact: true }).click()
  await expect(pill).toHaveCount(0)
})

test("an Agent acts in a tab by refs, hears what changed, and leaves the Person's secrets alone", async () => {
  const form = `<title>Form</title>
    <label>Name <input id="name"></label>
    <label>Password <input id="pw" type="password"></label>
    <label>Card <input autocomplete="cc-number"></label>
    <select aria-label="Size"><option value="s">Small</option><option value="l">Large</option></select>
    <button onclick="out.textContent = 'Hello ' + document.getElementById('name').value + ', ' + document.querySelector('select').value">Greet</button>
    <button onclick="setTimeout(() => out.textContent = 'Late', 300)">Later</button>
    <a href="/second">Next</a> <a href="/second" target="_blank">Elsewhere</a>
    <a href="/file.bin">Get</a>
    <form onsubmit="event.preventDefault(); out.textContent = 'Sent ' + q.value"><input id="q" aria-label="Query"></form>
    <p id="out"></p>`
  const address = await serve({
    "/": form,
    "/second": "<title>Second</title>",
    "/file.bin": "bytes",
  })
  window = await startWindow()
  const { app, page } = window
  const { composer } = await cardTask(window, "hello")
  const tab = await lentTab(window, `${address}/`)
  const snapshot = () => agentSays(window, "browser_snapshot", { tab })
  const act = (args: object) =>
    agentSays(window, "browser_act", { tab, ...args })
  /** The ref of the element of `role` and `name` in `tree`. */
  const ref = (tree: string, role: string, name: string) =>
    new RegExp(`${role} "${name}"[^\\n]*\\[ref=(e\\d+)\\]`).exec(tree)?.[1] ??
    `no ${role} "${name}" in ${tree}`

  // Fill, select and click answer in a line; the page shows what they did.
  let tree = await snapshot()
  const name = ref(tree, "textbox", "Name")
  expect(await act({ action: "fill", ref: name, text: "Roma" })).toBe(
    `Filled ${name}.`
  )
  const size = ref(tree, "combobox", "Size")
  expect(await act({ action: "select", ref: size, values: ["Large"] })).toBe(
    `Selected "Large" in ${size}.`
  )
  // An option the list does not have is refused at once, naming them all.
  const none = await agentCalls(window, "browser_act", {
    tab,
    action: "select",
    ref: size,
    values: ["large"],
  })
  expect(none.content[0]!.text).toBe(
    `Refused (invalid): ${size} has no option "large". Its options: "Small", "Large". Nothing was done.`
  )
  const greet = ref(tree, "button", "Greet")
  expect(await act({ action: "click", ref: greet })).toBe(`Clicked ${greet}.`)
  expect(await snapshot()).toContain("Hello Roma, l")
  // Keys go to the tab, never to where the Person's focus is.
  const query = ref(tree, "textbox", "Query")
  expect(await act({ action: "type", ref: query, text: "a b" })).toBe(
    `Typed into ${query}.`
  )
  expect(await act({ action: "press", ref: query, key: "Enter" })).toBe(
    `Pressed Enter in ${query}.`
  )
  expect(await snapshot()).toContain("Sent a b")
  await expect(composer).toHaveText("")

  // Banda's keys are the Person's alone: an Agent's press of one is
  // refused before the hands touch the page, and no Banda action runs:
  // the Pane stays, its address bar takes no focus, and the page's
  // fields keep their text and their focus. The mod's own press is the
  // page's.
  tree = await snapshot()
  expect(tree).toMatch(
    new RegExp(`textbox "Query" \\[active\\] \\[ref=${query}\\]: a b\\n`)
  )
  for (const key of ["Alt+W", "ControlOrMeta+L", "Alt+O"]) {
    const refused = await agentCalls(window, "browser_act", {
      tab,
      action: "press",
      ref: name,
      key,
    })
    expect(refused.content[0]!.text).toBe(
      `Refused (forbidden): ${key} is one of Banda's keys, which only the Person presses. Nothing was done.`
    )
  }
  expect(await snapshot()).toBe(tree)
  expect(await act({ action: "press", ref: query, key: "Alt" })).toBe(
    `Pressed Alt in ${query}.`
  )
  // A modifier Playwright has not is refused, never left out.
  const ctrl = await agentCalls(window, "browser_act", {
    tab,
    action: "press",
    ref: query,
    key: "Ctrl+W",
  })
  expect(ctrl.content[0]!.text).toBe(
    `Refused (invalid): "Ctrl" is not a modifier: press knows Control, Shift, Alt, Meta and ControlOrMeta. Nothing was done.`
  )
  // The Person's own press comes after them, and works.
  await expect(addressBar(page)).not.toBeFocused()
  await pressInPage(app, "L", ["control"])
  await expect(addressBar(page)).toBeFocused()
  await expect(page.getByRole("region", { name: "Form" })).toBeVisible()
  await addressBar(page).press("Escape")

  // A password or a card is the Person's to fill, and a snapshot hides
  // what the Person put there.
  tree = await snapshot()
  for (const field of ["Password", "Card"]) {
    const refused = await agentCalls(window, "browser_act", {
      tab,
      action: "type",
      ref: ref(tree, "textbox", field),
      text: "1234",
    })
    expect(refused.isError).toBe(true)
    expect(refused.content[0]!.text).toContain("Refused (forbidden)")
    expect(refused.content[0]!.text).toContain("the Person's to fill")
  }
  await inPages(app, 'document.getElementById("pw").value = "hunter2"')
  const masked = await snapshot()
  expect(masked).not.toContain("hunter2")
  expect(masked).toMatch(/textbox "Password" \[ref=e\d+\]: ••••/)
  expect(masked).toMatch(/textbox "Name" \[ref=e\d+\]: Roma/)

  // The Person clicks in the page: the next answer says so, once.
  await page.locator("[data-held-by]").click()
  const said = await act({ action: "hover", ref: greet })
  expect(said).toBe(
    `Hovered over ${greet}. The Person also acted on this page since your last snapshot. Take a new snapshot before you act by ref.`
  )
  expect(await act({ action: "hover", ref: greet })).toBe(
    `Hovered over ${greet}.`
  )

  // A wait holds until the page shows the text, or refuses after its time.
  tree = await snapshot()
  await act({ action: "click", ref: ref(tree, "button", "Later") })
  expect(
    await agentSays(window, "browser_wait_for", { tab, text: "Late" })
  ).toBe(`The page shows "Late". Tab ${tab} shows ${address}/, titled "Form".`)
  const never = await agentCalls(window, "browser_wait_for", {
    tab,
    text: "Never",
    seconds: 1,
  })
  expect(never.content[0]!.text).toContain(`did not show "Never" within 1 s`)

  // A download and a new address are said; a tab the page opens is the
  // Person's, as its page is, and none of the Agent's until they lend it.
  const get = ref(tree, "link", "Get")
  expect(await act({ action: "click", ref: get })).toBe(
    `Clicked ${get}. It began to download "file.bin".`
  )
  const elsewhere = ref(tree, "link", "Elsewhere")
  expect(await act({ action: "click", ref: elsewhere })).toBe(
    `Clicked ${elsewhere}.`
  )
  expect(await agentAnswers(window, "browser_tabs", {})).toHaveLength(1)
  const next = ref(tree, "link", "Next")
  expect(await act({ action: "click", ref: next })).toBe(
    `Clicked ${next}. Tab ${tab} shows ${address}/second, titled "Second".`
  )
  // A ref of a page gone is refused, and says to look again.
  const stale = await agentCalls(window, "browser_act", {
    tab,
    action: "click",
    ref: greet,
  })
  expect(stale.content[0]!.text).toContain("take a new snapshot")
})

/**
 * An extension as the Chrome Web Store installs one, in the browser's
 * profile: its `key` names it. Its button has a badge and a popup, which
 * opens a tab at `?open=` of its own address.
 */
function storeExtension(): { id: string; files: Record<string, string> } {
  const { publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 })
  const der = publicKey.export({ type: "spki", format: "der" })
  const id = [...createHash("sha256").update(der).digest("hex").slice(0, 32)]
    .map((digit) => String.fromCharCode(97 + parseInt(digit, 16)))
    .join("")
  const folder = `state/window/Extensions/${id}/1.0.0_0`
  const manifest = {
    manifest_version: 3,
    name: "Fixture",
    version: "1.0.0",
    key: der.toString("base64"),
    action: { default_title: "Fixture", default_popup: "popup.html" },
    background: { service_worker: "worker.js" },
    permissions: ["tabs"],
  }
  return {
    id,
    files: {
      [`${folder}/manifest.json`]: JSON.stringify(manifest),
      [`${folder}/worker.js`]: `chrome.tabs.onUpdated.addListener((tabId, change) => {
        if (change.status === "complete") chrome.action.setBadgeText({ tabId, text: "7" })
      })`,
      [`${folder}/popup.html`]:
        '<body style="width:220px;height:90px"><p>From the popup</p><script src="popup.js"></script></body>',
      [`${folder}/popup.js`]:
        "window.openTab = (url) => chrome.tabs.create({ url })",
    },
  }
}

test("an extension's button shows its popup, which opens a tab", async () => {
  const address = await serve({
    "/": "<title>Alpha</title>",
    "/delta": "<title>Delta</title>",
  })
  const extension = storeExtension()
  window = await startWindow({ files: extension.files })
  const { app, page, dir } = window
  await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  const tabs = page.getByRole("tablist", { name: "Tabs" })
  await expect(tabs.getByRole("tab")).toHaveText(["Alpha"])

  // The extensions' menu lists it; its pin puts it on the row, in
  // browser.toml.
  await page.getByRole("button", { name: "Extensions" }).click()
  await expect(page.getByRole("menuitem", { name: /Fixture/ })).toBeVisible()
  await page.getByRole("button", { name: "Pin Fixture" }).click()
  const file = join(dir, "config/browser.toml")
  await expect
    .poll(() => textOf(file))
    .toContain(`pinned = ["${extension.id}"]`)
  await page.keyboard.press("Escape")
  // Its worker sets the badge: workers have their APIs only in the sandbox.
  const button = page.getByRole("button", {
    name: SANDBOXED ? "Fixture (7)" : "Fixture",
    exact: true,
  })
  await expect(button).toBeVisible()

  // Its popup opens in the window under it, as large as its page: 220
  // pixels and the page's margins;
  // a second click closes it.
  await button.click()
  await expect.poll(() => popupBox(app)).toMatchObject({ width: 236 })
  const shown = (await popupBox(app))!
  const under = (await button.boundingBox())!
  expect(shown.y).toBeGreaterThan(under.y + under.height)
  expect(shown.x + shown.width).toBeCloseTo(under.x + under.width, -1)
  await page.screenshot({ path: "test-results/browser-extension-popup.png" })
  await button.click()
  await expect.poll(() => popupBox(app)).toBeNull()
  await button.click()
  await expect.poll(() => popupBox(app)).not.toBeNull()

  // A tab it opens is a tab of this browser, and shows. The popup closes
  // as it does, so nothing waits on the page it ran in.
  await openInPopup(app, `${address}/delta`)
  await expect(tabs.getByRole("tab")).toHaveText(["Alpha", "Delta"])
  await expect(tabs.getByRole("tab", { name: "Delta" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
  // The popup lost the focus to the new tab, so it closed.
  await expect.poll(() => popupBox(app)).toBeNull()
})

test("with a Task in a window of its own, an extension's popup shows there, and the tab it opens is one of the browser there (#4889)", async () => {
  const address = await serve({
    "/": "<title>Alpha</title>",
    "/delta": "<title>Delta</title>",
    "/epsilon": "<title>Epsilon</title>",
    "/gamma": "<title>Gamma</title>",
  })
  const { files } = storeExtension()
  window = await startWindow({ files })
  const { app, page } = window
  const { composer } = await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Alpha" })).toBeVisible()
  await composer.click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await liesOver(popped.locator("[data-holds]"))
  await popped.setViewportSize({ width: 1280, height: 800 })

  await popped.getByRole("button", { name: "Extensions" }).click()
  await popped.getByRole("button", { name: "Pin Fixture" }).click()
  await popped.keyboard.press("Escape")
  const button = popped.getByRole("button", { name: /^Fixture/ })
  await button.click()
  const there = new URL(popped.url()).hash
  await expect.poll(() => popupBox(app, there)).not.toBeNull()
  const under = (await button.boundingBox())!
  const shown = (await popupBox(app, there))!
  expect(shown.y).toBeGreaterThan(under.y + under.height)

  await openInPopup(app, `${address}/delta`)
  const tabs = popped.getByRole("tablist", { name: "Tabs" }).getByRole("tab")
  await expect(tabs).toHaveText(["Alpha", "Delta"])
  await expect(tabs.last()).toHaveAttribute("aria-selected", "true")
  await expect.poll(() => popupBox(app, there)).toBeNull()
  await expect(page.locator("webview")).toHaveCount(0)

  // With a browser in Banda's window too, each window's button shows the
  // popup in its own, at the first click, and its tab opens there, though
  // a headless window says not that it took the focus.
  await cardTask(window, "second")
  const here = await openBrowser(page)
  await here.fill(`${address}/gamma`)
  await here.press("Enter")
  await expect(page.getByRole("region", { name: "Gamma" })).toBeVisible()
  await page.getByRole("button", { name: /^Fixture/ }).click()
  await expect.poll(() => popupBox(app)).not.toBeNull()
  await button.click()
  await expect.poll(() => popupBox(app, there)).not.toBeNull()
  expect(await popupBox(app)).toBeNull()
  await openInPopup(app, `${address}/epsilon`)
  await expect(tabs).toHaveText(["Alpha", "Delta", "Epsilon"])
})

/** Asks the extension's popup for a tab at `url`. Its answer is not
 * waited for: the popup closes as the tab takes the focus. */
const openInPopup = (app: ElectronApplication, url: string) =>
  app.evaluate(({ webContents }, url) => {
    const popup = webContents
      .getAllWebContents()
      .find((each) => each.getURL().endsWith("/popup.html"))
    void popup?.executeJavaScript(`void openTab(${JSON.stringify(url)})`)
  }, url)

/** Where an extension's popup shows in the window at `hash`, Banda's as it
 * is left out; none while none does. */
function popupBox(app: ElectronApplication, hash = "") {
  return app.evaluate(({ BrowserWindow }, hash) => {
    const window = BrowserWindow.getAllWindows().find(
      (each) => new URL(each.webContents.getURL()).hash === hash
    )
    const views = window?.contentView.children ?? []
    const popup = views.find(
      (view) =>
        "webContents" in view &&
        (view.webContents as Electron.WebContents)
          .getURL()
          .endsWith("/popup.html")
    )
    return popup?.getBounds() ?? null
  }, hash)
}

test("a page that paints no background lies on white, as in a browser, unless it asks for dark", async () => {
  const address = await serve({
    "/": '<title>Plain</title><a href="/night">Night</a>',
    "/night":
      '<meta name="color-scheme" content="dark"><title>Night</title><p>Night</p>',
  })
  window = await startWindow({ look: 'mode = "dark"\n' })
  const { app, page } = window
  const { composer } = await cardTask(window, "start")
  await expect(composer).toBeFocused()
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  await expect(page.getByRole("region", { name: "Plain" })).toBeVisible()
  const held = page.locator("[data-held-by]")
  // A pixel of the page where it draws nothing: its bottom middle, clear
  // of the tile's rounded corners.
  const canvas = async () => {
    const box = (await held.boundingBox())!
    return app.evaluate(
      async ({ BrowserWindow }, at) => {
        const shot = await BrowserWindow.getAllWindows()[0].capturePage({
          x: Math.round(at.x),
          y: Math.round(at.y),
          width: 1,
          height: 1,
        })
        const [b, g, r] = shot.toBitmap()
        return [r, g, b]
      },
      { x: box.x + box.width / 2, y: box.y + box.height - 8 }
    )
  }
  // Banda is dark, but the page asks for nothing: white, as Chrome paints
  // it, so its black text reads.
  await expect.poll(canvas).toEqual([255, 255, 255])
  // A page that asks for dark lies on a browser's dark canvas.
  await inPages(app, "document.querySelector('a').click()")
  await expect(page.getByRole("region", { name: "Night" })).toBeVisible()
  await expect.poll(canvas).toEqual([18, 18, 18])
})

test("a browser's page in the card is as bright as the Panes beside it, wherever the keys are", async () => {
  const address = await serve({
    "/": "<title>Steady page</title><p>Steady page</p>",
  })
  window = await startWindow({ look: "[tile]\ndim-inactive = 0.5\n" })
  const { page } = window
  const { composer } = await cardTask(window, "start")
  const bar = await openBrowser(page)
  await bar.fill(address)
  await bar.press("Enter")
  const browser = page.getByRole("region", { name: "Steady page", exact: true })
  await expect(browser).toHaveAttribute("data-focused", "true")
  // The card darkens none of its Panes, the veil over a page neither.
  const veil = page.locator("[data-held-by] > div").last()
  await expect(veil).toHaveCSS("opacity", "0")
  await composer.click()
  await expect(browser).toHaveAttribute("data-focused", "false")
  await page.waitForTimeout(300)
  await expect(veil).toHaveCSS("opacity", "0")
})

test("on glass a terminal and a browser's page are as clear as any tile", async () => {
  const address = await serve({ "/": "<title>Alpha</title><p>Alpha</p>" })
  window = await startWindow({ look: GLASS })
  const { page, dir } = window
  wallpaper(dir)
  await expect(page.locator("html")).toHaveAttribute("data-glass", "")
  const { composer } = await cardTask(window, "start")
  await expect(composer).toBeFocused()

  // A terminal's screen is clear where nothing is written: its tile shows.
  await openNew(page, "Terminal")
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  const corner = await screen
    .locator("canvas")
    .evaluate((canvas: HTMLCanvasElement) => {
      const context = canvas.getContext("2d")!
      const { width, height } = canvas
      return context.getImageData(width - 2, height - 2, 1, 1).data[3]
    })
  expect(corner).toBe(0)

  // A page is as dense as a tile, over its own tile left clear: solid, as
  // the tiles are over glass (ADR 0075).
  const bar = await openBrowser(page)
  await bar.fill(address.replace("http://", ""))
  await bar.press("Enter")
  const tile = page.getByRole("region", { name: "Alpha" })
  await expect(tile).toHaveCSS("background-color", "rgba(0, 0, 0, 0)")
  const held = page.locator("[data-held-by]")
  await expect(held).toHaveCSS("opacity", "1")

  // On a solid desk the page is solid.
  writeFileSync(join(dir, "config/look.toml"), `${GLASS}glass = false\n`)
  await expect(page.locator("html")).not.toHaveAttribute("data-glass")
  await expect(held).toHaveCSS("opacity", "1")
})

test("page dialogs stay in their tab and the Person and Agent answer the same dialog once", async () => {
  const address = await serve({
    "/": `<title>Dialogs</title>
      <button onclick="out.textContent = String(confirm('Remove tea?'))">Confirm</button>
      <button onclick="out.textContent = JSON.stringify(prompt('Gift message?', 'Enjoy your tea!'))">Prompt</button>
      <button onclick="alert('Basket updated'); out.textContent = 'Alert done'">Alert</button>
      <button onclick="out.textContent = JSON.stringify(frames[0].prompt('Frame message?', 'Frame default'))">Frame prompt</button>
      <iframe src="/frame"></iframe>
      <p id="out"></p>`,
    "/frame": "<title>Child</title>",
    "/onload": "<title>On load</title><script>alert('Hello on load')</script>",
  })
  window = await startWindow()
  const { page } = window
  // The Electron test harness also attaches a CDP client to webviews.
  // Keep that client from auto-dismissing dialogs behind Banda's UI.
  window.app.context().on("page", (entry) => entry.on("dialog", () => {}))
  for (const entry of window.app.context().pages()) entry.on("dialog", () => {})
  await cardTask(window, "hello")
  const tab = await lentTab(window, address)
  const snapshot = () => agentSays(window, "browser_snapshot", { tab })
  const click = async (name: string) => {
    const tree = await snapshot()
    const ref = new RegExp(`button "${name}"[^\\n]*\\[ref=(e\\d+)\\]`).exec(
      tree
    )![1]
    const said = await agentSays(window, "browser_act", {
      tab,
      action: "click",
      ref,
    })
    expect(said).toMatch(/dialog \(id ([^)]+)\)/)
    return /dialog \(id ([^)]+)\)/.exec(said)![1]
  }
  const card = page.getByRole("dialog", { name: /says/ })
  const first = await click("Confirm")
  await expect(card).toContainText("Remove tea?")
  await page.screenshot({ path: "test-results/browser-page-dialog.png" })
  expect(await snapshot()).toContain(`confirm dialog (id ${first})`)
  const bounds = await card.boundingBox()
  const view = await page.locator("[data-held-by]").boundingBox()
  expect(
    Math.abs(bounds!.x + bounds!.width / 2 - view!.x - view!.width / 2)
  ).toBeLessThan(3)
  expect(
    Math.abs(bounds!.y + bounds!.height / 2 - view!.y - view!.height / 2)
  ).toBeLessThan(3)
  await card.getByRole("button", { name: "Cancel", exact: true }).click()
  await expect(card).toHaveCount(0)
  expect(await snapshot()).toContain("false")
  const stale = await agentCalls(window, "browser_act", {
    tab,
    action: "dialog_accept",
    dialog: first,
  })
  expect(stale.content[0]!.text).toContain("Refused (conflict)")

  const accepted = await click("Confirm")
  await agentSays(window, "browser_act", {
    tab,
    action: "dialog_accept",
    dialog: accepted,
  })
  expect(await snapshot()).toContain("true")

  const prompt = await click("Prompt")
  await expect(card.getByRole("textbox", { name: "Response" })).toHaveValue(
    "Enjoy your tea!"
  )
  await card.getByRole("textbox", { name: "Response" }).fill("For Roma")
  await page.getByRole("button", { name: "New tab", exact: true }).click()
  await expect(card).toHaveCount(0)
  await page
    .getByRole("tablist", { name: "Tabs" })
    .getByRole("tab", { name: "Dialogs", exact: true })
    .click()
  await expect(card.getByRole("textbox", { name: "Response" })).toHaveValue(
    "For Roma"
  )
  // An empty submitted string is a value; dismissing a prompt returns null.
  await agentSays(window, "browser_act", {
    tab,
    action: "dialog_accept",
    dialog: prompt,
    text: "",
  })
  await expect(card).toHaveCount(0)
  expect(await snapshot()).toContain('""')
  const again = await click("Prompt")
  await agentSays(window, "browser_act", {
    tab,
    action: "dialog_dismiss",
    dialog: again,
  })
  expect(await snapshot()).toContain("null")

  const nested = await click("Frame prompt")
  await expect(card.getByRole("textbox", { name: "Response" })).toHaveValue(
    "Frame default"
  )
  await agentSays(window, "browser_act", {
    tab,
    action: "dialog_accept",
    dialog: nested,
    text: "From frame",
  })
  expect(await snapshot()).toContain("From frame")

  const alert = await click("Alert")
  await expect(
    card.getByRole("button", { name: "Cancel", exact: true })
  ).toHaveCount(0)
  await agentSays(window, "browser_handoff", { tab, why: "Check the basket" })
  const forbidden = await agentCalls(window, "browser_act", {
    tab,
    action: "dialog_accept",
    dialog: alert,
  })
  expect(forbidden.content[0]!.text).toContain("Refused (forbidden)")
  await card.getByRole("button", { name: "OK", exact: true }).click()
  await expect(card).toHaveCount(0)
  await page.getByRole("button", { name: "Done — hand back" }).click()
  expect(await snapshot()).toContain("Alert done")
  // A dialog a page shows as it loads is drawn too.
  for (const late of [false, true]) {
    if (late) await attachLate(page)
    await page.getByRole("button", { name: "New tab", exact: true }).click()
    await addressBar(page).fill(`${address}/onload`)
    await addressBar(page).press("Enter")
    await expect(card).toContainText("Hello on load")
    await card.getByRole("button", { name: "OK", exact: true }).click()
    await expect(card).toHaveCount(0)
  }
  expect(await missed(page)).toBe(1)
})

for (const dpr of [1, 2])
  test(`viewport screenshots retain corners and masks at native zoom and DPR ${dpr}`, async () => {
    const address = await serve({
      "/": `<title>Zoom corners</title><style>body{margin:0;height:2400px}.corner{position:fixed;width:80px;height:80px;z-index:2}.tl{top:0;left:0;background:red}.tr{top:0;right:0;background:blue}.bl{bottom:0;left:0;background:yellow}.br{bottom:0;right:0;background:lime}input{position:fixed;left:120px;top:100px;width:160px;height:40px}</style><i class="corner tl"></i><i class="corner tr"></i><i class="corner bl"></i><i class="corner br"></i><input type="password" value="synthetic-secret"><script>window.requestAnimationFrame=()=>{throw new Error('page-owned global')}</script>`,
    })
    window = await startWindow({
      deviceScaleFactor: dpr,
      files: { "config/browser.toml": "[agents]\nscreenshots = true\n" },
    })
    const { app, page } = window
    const host = await app.context().newCDPSession(page)
    await host.send("Emulation.clearDeviceMetricsOverride")
    await host.detach()
    await cardTask(window, "hello")
    const tab = await lentTab(window, address)
    await expect(
      page.getByRole("region", { name: "Zoom corners", exact: true })
    ).toBeVisible()
    // The webview is 300×150, an element's default, until its Tile lays it
    // out, and the page inside is that wide then too: read its size once it
    // has its own and the page has followed it.
    let view = { width: 0, height: 0 }
    await expect
      .poll(async () => {
        view = await page
          .locator("[data-held-by] webview")
          .evaluate((view) => ({
            width: view.clientWidth,
            height: view.clientHeight,
          }))
        const inner = await app.evaluate(
          ({ webContents }, tab) =>
            webContents.fromId(tab)!.executeJavaScript("innerWidth"),
          tab
        )
        const laid = view.width !== 300 || view.height !== 150
        return laid && inner === view.width
      })
      .toBe(true)
    for (const zoom of [1, 1.25, 0.8]) {
      for (const scroll of [0, 120]) {
        const at = await app.evaluate(
          async ({ webContents }, { tab, zoom, scroll }) => {
            const target = webContents.fromId(tab)!
            target.setZoomFactor(zoom)
            return target.executeJavaScriptInIsolatedWorld(1001, [
              {
                code: `new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => { scrollTo(0,${scroll}); const r=document.querySelector('input').getBoundingClientRect(); resolve({width:innerWidth,height:innerHeight,x:r.x+r.width/2,y:r.y+r.height/2}) })))`,
              },
            ])
          },
          { tab, zoom, scroll }
        )
        const result = await agentCalls(window, "browser_screenshot", { tab })
        expect(result.isError, result.content[0].text).toBeFalsy()
        const meta = JSON.parse(result.content[0].text)
        const image = result.content[1]!
        if (image.type !== "image") throw new Error("No image returned")
        const pixels = await app.evaluate(
          ({ nativeImage }, { data, at }) => {
            const image = nativeImage.createFromBuffer(
              Buffer.from(data, "base64")
            )
            const { width, height } = image.getSize()
            const pixels = image.toBitmap()
            const rgb = (x: number, y: number) =>
              [
                ...pixels.subarray(
                  (Math.floor(y) * width + Math.floor(x)) * 4,
                  (Math.floor(y) * width + Math.floor(x)) * 4 + 3
                ),
              ].reverse()
            return {
              width,
              height,
              tl: rgb(20, 20),
              tr: rgb(width - 40, 20),
              bl: rgb(20, height - 25),
              br: rgb(width - 40, height - 25),
              mask: rgb((at.x * width) / at.width, (at.y * height) / at.height),
            }
          },
          { data: image.data, at }
        )
        const scale = Math.min(
          1,
          1280 / Math.max(view.width * dpr, view.height * dpr)
        )
        expect(meta.width).toBeCloseTo(view.width * dpr * scale, 0)
        expect(meta.height).toBeCloseTo(view.height * dpr * scale, 0)
        expect(pixels.tl[0]).toBeGreaterThan(220)
        expect(pixels.tr[2]).toBeGreaterThan(220)
        expect(pixels.bl[0]).toBeGreaterThan(220)
        expect(pixels.bl[1]).toBeGreaterThan(220)
        expect(pixels.br[1]).toBeGreaterThan(220)
        expect(
          Math.max(...pixels.mask),
          JSON.stringify({ zoom, scroll, at, meta, pixels })
        ).toBeLessThan(20)
      }
    }
  })

test("browser screenshots are MCP images with masked fields and live Agent settings", async () => {
  const address = await serve({
    "/": `<title>Canvas</title><style>body{margin:0}input{position:absolute;left:20px;top:20px;width:200px;height:36px}input[autocomplete]{top:80px}iframe{position:absolute;left:0;top:140px;width:260px;height:100px;border:0}canvas{position:absolute;left:20px;top:260px}</style>
      <input type="password" value="secret-password"><input autocomplete="cc-number" value="4242424242424242">
      <iframe src="/frame"></iframe><canvas width="200" height="60"></canvas>
      <script>const ctx=document.querySelector('canvas').getContext('2d');ctx.fillStyle='#00ff00';ctx.fillRect(0,0,200,60)</script>`,
    "/frame":
      '<style>body{margin:0}input{width:200px;height:36px;margin:20px}</style><input autocomplete="cc-csc" value="123">',
    "/dialog": '<title>Dialog</title><script>alert("Answer first")</script>',
  })
  window = await startWindow()
  const { app, page, dir } = window
  // startWindow's host viewport emulation propagates to webviews without
  // resizing their native surfaces. Capture the native viewport instead.
  const hostSession = await app.context().newCDPSession(page)
  await hostSession.send("Emulation.clearDeviceMetricsOverride")
  await hostSession.detach()
  app.context().on("page", (entry) => entry.on("dialog", () => {}))
  await cardTask(window, "hello")
  const tab = await lentTab(window, address)
  const shot = () => agentCalls(window, "browser_screenshot", { tab })
  const disabled = await shot()
  expect(disabled.isError).toBe(true)
  expect(disabled.content).toHaveLength(1)
  expect(disabled.content[0].text).toContain("screenshots are disabled")

  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await settings.getByRole("button", { name: "Browser", exact: true }).click()
  const images = settings
    .locator('[data-key="agents.screenshots"]')
    .getByRole("switch")
  await expect(images).not.toBeChecked()
  await images.click()
  await expect(images).toBeChecked()
  const file = join(dir, "config/browser.toml")
  await expect.poll(() => textOf(file)).toContain("screenshots = true")
  await page.screenshot({ path: "test-results/browser-agent-settings.png" })
  const hidden = await shot()
  // A retained surface may still capture on some platforms. When none
  // exists, refuse with a useful recovery instead of returning an image.
  if (hidden.isError) {
    expect(hidden.content).toHaveLength(1)
    expect(hidden.content[0].text).toContain("Show this tab in a browser Pane")
  }
  await settings.getByRole("button", { name: "Close Settings" }).click()
  let result = await shot()
  await expect
    .poll(async () => {
      result = await shot()
      return result.isError ? result.content[0].text : "image"
    })
    .toBe("image")
  expect(result.content).toHaveLength(2)
  const meta = JSON.parse(result.content[0].text)
  expect(meta).toMatchObject({ tab, title: "Canvas", url: `${address}/` })
  const viewport = await page
    .locator("[data-held-by] webview")
    .evaluate((view) => ({
      width: view.clientWidth,
      height: view.clientHeight,
    }))
  expect(meta).toMatchObject(viewport)
  expect(meta.width).toBeGreaterThan(0)
  expect(Math.max(meta.width, meta.height)).toBeLessThanOrEqual(1280)
  expect(meta.pictures).toBeUndefined()
  const image = result.content[1]!
  if (image.type !== "image") throw new Error("MCP returned no image")
  expect(image.mimeType).toBe("image/jpeg")
  const bytes = Buffer.from(image.data, "base64")
  expect(bytes.length).toBeLessThanOrEqual(1024 * 1024)
  expect([...bytes.subarray(0, 3)]).toEqual([255, 216, 255])
  // JPEG pixels prove capture and masking, including the child frame.
  const samples = await app.evaluate(({ nativeImage }, data) => {
    const image = nativeImage.createFromBuffer(Buffer.from(data, "base64"))
    const size = image.getSize()
    const bitmap = image.toBitmap()
    const at = (x: number, y: number) => [
      ...bitmap.subarray(
        (y * size.width + x) * 4,
        (y * size.width + x) * 4 + 3
      ),
    ]
    return {
      size,
      password: at(100, 35),
      card: at(100, 100),
      frame: at(100, 190),
      canvas: at(100, 265),
    }
  }, image.data)
  expect(samples.size).toEqual({ width: meta.width, height: meta.height })
  for (const pixel of [samples.password, samples.card, samples.frame])
    expect(Math.max(...pixel)).toBeLessThan(20)
  expect(samples.canvas[1]).toBeGreaterThan(220)

  // A capture Electron never answers is refused in time, with what to do,
  // and keeps no later one: the next is asked of Electron anew (#4017).
  await app.evaluate(({ webContents }, url) => {
    const tab = webContents
      .getAllWebContents()
      .find((one) => one.getType() === "webview" && one.getURL() === url)!
    const capturePage = tab.capturePage
    tab.capturePage = () => {
      tab.capturePage = capturePage
      return new Promise(() => {})
    }
  }, `${address}/`)
  const asked = Date.now()
  const hung = await shot()
  expect(hung.isError).toBe(true)
  expect(hung.content[0].text).toContain("Show this tab in a browser Pane")
  expect(Date.now() - asked).toBeLessThan(15_000)
  const after = await shot()
  expect(after.isError, after.content[0].text).toBeFalsy()

  // A resize follows the actual native viewport; zoom/HiDPI cases above
  // exercise bounding when physical pixels exceed the image limit.
  await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]!.setContentSize(1800, 1600)
  )
  await expect
    .poll(async () => {
      const large = await shot()
      expect(large.isError, large.content[0].text).toBeFalsy()
      const meta = JSON.parse(large.content[0].text)
      const view = await page
        .locator("[data-held-by] webview")
        .evaluate((view) => ({
          width: view.clientWidth,
          height: view.clientHeight,
        }))
      return (
        Math.max(meta.width, meta.height) ===
        Math.min(1280, Math.max(view.width, view.height))
      )
    })
    .toBe(true)

  // Turning tools off also refuses calls in already established Threads.
  await page.keyboard.press("Alt+Comma")
  await settings.getByRole("button", { name: "Browser", exact: true }).click()
  const enabled = settings
    .locator('[data-key="agents.enabled"]')
    .getByRole("switch")
  await enabled.click()
  await expect.poll(() => textOf(file)).toContain("enabled = false")
  await expect
    .poll(async () => (await agentCalls(window, "browser_tabs", {})).isError)
    .toBe(true)
  // The engine reads the file as each call comes, and refuses the list
  // at once; the window, which pictures its own tab, hears the change a
  // moment later.
  await expect.poll(async () => (await shot()).isError).toBe(true)
  const blocked = await shot()
  expect(blocked.content).toHaveLength(1)
  // The switch turns what it shows, and it shows the file a moment after
  // the engine refuses by it: clicked before, it writes `false` again.
  await expect(enabled).not.toBeChecked()
  await enabled.click()
  // A line of its own: the file's comments name the default so too.
  await expect.poll(() => textOf(file)).toMatch(/^enabled = true$/m)
  await expect
    .poll(
      async () =>
        (await agentCalls(window, "browser_tabs", {})).isError ?? false
    )
    .toBe(false)

  await agentSays(window, "browser_handoff", { tab, why: "Check the image" })
  const handed = await shot()
  expect(handed.isError).toBe(true)
  expect(handed.content[0].text).toContain("handed tab")
  expect(handed.content).toHaveLength(1)
  // The same site permissions gate image data.
  writeFileSync(
    file,
    textOf(file) + '\n[agents.sites]\n"denied.localhost" = "deny"\n'
  )
  await expect(
    settings.getByRole("radiogroup", { name: "denied.localhost for Agents" })
  ).toHaveCount(1)
  const deniedAddress = address.replace("127.0.0.1", "denied.localhost")
  await settings.getByRole("button", { name: "Close Settings" }).click()
  const deniedTab = await lentTab(window, deniedAddress)
  const denied = await agentCalls(window, "browser_screenshot", {
    tab: deniedTab,
  })
  expect(denied.isError).toBe(true)
  expect(denied.content).toHaveLength(1)
  expect(denied.content[0].text).toContain("lets no Agent")

  const dialogTab = await lentTab(window, `${address}/dialog`)
  const dialog = await agentCalls(window, "browser_screenshot", {
    tab: dialogTab,
  })
  expect(dialog.isError).toBe(true)
  expect(dialog.content).toHaveLength(1)
  expect(dialog.content[0].text).toContain("open dialog")
  await page
    .getByRole("dialog", { name: /says/ })
    .getByRole("button", { name: "OK", exact: true })
    .click()
})

test("secret fields in frames and shadow roots refuse keys and keep safe snapshot refs", async () => {
  const address = await serve({
    "/": `<title>Fields</title>
      <input aria-label="Password" type="password" value="trial-password">
      <input aria-label="Numeric card" type="number" autocomplete="cc-number" value="246813579">
      <input aria-label="CVV" autocomplete="cc-csc" value="2">
      <textarea aria-label="Card notes" autocomplete="cc-number">445566</textarea>
      <input aria-label="Name"><div contenteditable="true" role="textbox" aria-label="Rich password" autocomplete="current-password">rich-secret-only</div>
      <iframe src="/frame"></iframe><div id="shadow"></div>
      <script>document.querySelector('#shadow').attachShadow({mode:'open'}).innerHTML='<input aria-label="Shadow password" type="password" value="shadow-secret">'</script>`,
    "/frame":
      '<input aria-label="Frame card" autocomplete="cc-number" value="112233445"><input aria-label="Frame password" type="password" value="frame-secret">',
  })
  window = await startWindow()
  const { app } = window
  await cardTask(window, "hello")
  const tab = await lentTab(window, address)
  const tree = await agentSays(window, "browser_snapshot", { tab })
  for (const value of [
    "trial-password",
    "246813579",
    "445566",
    "112233445",
    "shadow-secret",
    "frame-secret",
    "rich-secret-only",
  ])
    expect(tree).not.toContain(value)
  expect(tree).toMatch(/spinbutton "Numeric card" \[ref=e\d+\]: "••••"/)
  expect(tree).toMatch(/textbox "CVV" \[ref=e\d+\]: "••••"/)
  const ref = (name: string) =>
    new RegExp(`(?:textbox|spinbutton) "${name}" \\[ref=([^\\]]+)\\]`).exec(
      tree
    )![1]!
  const refusedKey = async (key: string, target?: string) => {
    const result = await agentCalls(window, "browser_act", {
      tab,
      action: "press",
      key,
      ...(target ? { ref: target } : {}),
    })
    expect(result.isError).toBe(true)
    expect(result.content[0].text).toContain("Refused (forbidden)")
    expect(result.content[0].text).toContain("browser_handoff")
  }
  await refusedKey("Shift+A", ref("Password"))
  await refusedKey("Shift+A", ref("Rich password"))
  await refusedKey("ArrowUp", ref("Numeric card"))
  await refusedKey("Delete", ref("CVV"))
  for (const name of ["Frame password", "Shadow password"]) {
    await agentSays(window, "browser_act", {
      tab,
      action: "click",
      ref: ref(name),
    })
    await refusedKey("Q")
  }
  // The same keyboard still edits a field that belongs to the task.
  await agentSays(window, "browser_act", {
    tab,
    action: "fill",
    ref: ref("Name"),
    text: "Roma",
  })
  await agentSays(window, "browser_act", {
    tab,
    action: "press",
    ref: ref("Name"),
    key: "Shift+A",
  })
  const values = await inPages(
    app,
    '({name:document.querySelector("[aria-label=Name]").value,password:document.querySelector("[aria-label=Password]").value,card:document.querySelector("[aria-label=\\"Numeric card\\"]").value,cvv:document.querySelector("[aria-label=CVV]").value,frame:document.querySelector("iframe").contentDocument.querySelector("[type=password]").value,shadow:document.querySelector("#shadow").shadowRoot.querySelector("input").value})'
  )
  expect(values).toEqual([
    {
      name: "RomaA",
      password: "trial-password",
      card: "246813579",
      cvv: "2",
      frame: "frame-secret",
      shadow: "shadow-secret",
    },
  ])
})
