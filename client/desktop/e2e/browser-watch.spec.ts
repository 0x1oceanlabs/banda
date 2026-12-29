/**
 * A browser Pane watches a machine's tab (ADR 0132, slice 2), the
 * Person acts in it (slice 3), and its Task has its docked tab (#2030): the
 * Mac watches a tab arc's Agent opened
 * in arc's own Chromium, which has no window, on arc.ts's arc. Only where `BANDA_CHROMIUM` names Chrome for
 * Testing's headless shell as the engine fetches it,
 * `<folder>/<version>/chrome-headless-shell-<system>/chrome-headless-shell`,
 * on a system that lets its sandbox be: arc's engine takes that folder
 * for its own. With BANDA_E2E_SHOTS set to a folder, it leaves pictures.
 */
import { writeFileSync } from "node:fs"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import {
  type Browser,
  chromium,
  expect,
  type Locator,
  type Page,
  test,
} from "@playwright/test"
import {
  type Arc,
  leftNothingRunning,
  newArc,
  put,
  runsOn,
  shot,
  SHOTS,
  withArc,
} from "./arc"
import {
  agentAnswers,
  agentCalls,
  agentSays,
  lendChromium,
  CHROMIUM,
  deadPort,
  sidebarOf,
  startWindow,
  toastsOf,
  type Window,
} from "./window"

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined
let site: Server | undefined
let phones: Browser | undefined

test.afterEach(async () => {
  await phones?.close()
  phones = undefined
  await window?.close()
  await stopArc?.()
  arc?.close()
  site?.close()
  window = arc = stopArc = site = undefined
})

/** What arc's Agent is asked: it works on a call until it is told what
 * the call answered, and then on. */
const TITLE = "doing fetch pulls"

/** A page with a button, a field, a button that asks a name and one
 * that copies, each at a place a test knows: the title says what the
 * Person did there, and the name button the name it was told. */
const page = (title: string) =>
  `<!doctype html><title>${title}</title><meta name="viewport" content="width=device-width"><body style="margin:0;font:16px sans-serif"><button style="position:absolute;left:40px;top:40px;width:200px;height:60px" onclick="document.title='Merged'">Merge</button><input aria-label="Name" style="position:absolute;left:40px;top:140px;width:200px;height:40px" oninput="document.title='Typed '+this.value"><button style="position:absolute;left:280px;top:40px;width:120px;height:60px" onclick="this.textContent='Named '+prompt('Your name?','Ada')">Name</button><button style="position:absolute;left:280px;top:140px;width:120px;height:40px" onclick="navigator.clipboard.writeText('git clone arc')">Copy</button><h1 style="padding:200px 24px 0">${title}</h1>`

/** The test site's icon (#4343). */
const ICON = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" rx="4" fill="#2f81f7"/></svg>`

/** A page with a file chooser, whose title says what it was given, or
 * that it was cancelled (#3559). */
const UPLOAD = `<!doctype html><title>Upload</title><body style="margin:0"><input type="file" aria-label="Upload" style="position:absolute;left:40px;top:40px;width:240px;height:60px" onchange="document.title='Got '+[...this.files].map((f)=>f.name+' '+f.size).join(', ')" oncancel="document.title='No file'"><div style="position:fixed;left:0;right:0;top:120px;bottom:0" ondragover="event.preventDefault()" ondrop="event.preventDefault();document.title='Dropped '+[...event.dataTransfer.files].map((f)=>f.name+' '+f.size).join(', ')">Drop here</div>`

/** The pages of the test's site that are titled by their paths. */
const TITLES: Record<string, string> = {
  "/next": "Next page",
  "/issues": "Issues",
  "/actions": "Actions",
  "/settings": "Settings",
}

/**
 * arc's Agent opens a tab on arc while the Mac's window shows its Task:
 * the window, the Task, the browser Pane that came by itself beside it,
 * and where the test's site is.
 */
async function watching() {
  site = createServer((request, answer) => {
    // An address that leads to itself never opens.
    if (request.url === "/report")
      return void answer.writeHead(302, { location: "/report" }).end()
    // Its icon, which arc's list says as each page loads (#4343).
    if (request.url === "/favicon.ico")
      return void answer.setHeader("content-type", "image/svg+xml").end(ICON)
    answer.setHeader("content-type", "text/html")
    answer.end(
      request.url === "/upload"
        ? UPLOAD
        : page(TITLES[request.url ?? ""] ?? "Pull requests")
    )
  })
  await new Promise<void>((listening) =>
    site!.listen(0, "127.0.0.1", listening)
  )
  const at = `http://127.0.0.1:${(site.address() as AddressInfo).port}`

  // Its Chromium makes its sandbox's namespace itself.
  arc = newArc({ bare: true })
  lendChromium(join(arc.dir, "data"))
  stopArc = await arc.start()
  const folder = join(arc.code.arc, "banda")
  put(arc.disk(folder), { "README.md": "arc\n" })
  const project = JSON.parse(arc.banda("project", "add", folder)).ok
    .id as string
  arc.send(project, TITLE)
  await expect
    .poll(() => arc!.states(project).find(([one]) => one === TITLE)?.[1])
    .toBe("running")

  window = await withArc(arc)
  const { page: shown } = window
  await sidebarOf(shown)
    .getByRole("option", { name: new RegExp(`^${TITLE},`) })
    .click()
  const thread = shown.getByRole("region", { name: TITLE, exact: true })
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(composer).toBeVisible()

  // arc has no window, so its Agent's tab opens in arc's own Chromium,
  // while the Task is shown and its turn runs. No line of the Task names
  // the tab: its docked tab does not hang on one, shown or folded.
  const opened = await agentSays({ dir: arc.dir }, "browser_open", {
    url: `${at}/`,
  })
  expect(opened).toMatch(/^Opened tab 100001\. /)

  // It appears by itself beside the Task, drawn from its frames, and the
  // Person's Pane keeps the focus.
  const watched = shown.locator("[data-watched]")
  await expect(watched).toHaveAttribute("data-watched", "live")
  const browser = shown.locator("[data-tile]").filter({ has: watched })
  await expect(thread).toHaveAttribute("data-focused", "true")
  return { shown, thread, browser, watched, at, arc: arc.dir, folder, project }
}

/** Waits until `element` came in whole: its animations and transitions
 * are over. */
const settled = (element: Locator) =>
  expect
    .poll(() =>
      element.evaluate(
        (one) =>
          getComputedStyle(one).opacity === "1" &&
          one.getAnimations().every((each) => each.playState !== "running")
      )
    )
    .toBe(true)

/** Waits until `agent`, arc's, reads `words` in the page of its tab. */
const pageReads = (agent: { dir: string }, words: string) =>
  expect
    .poll(() => agentSays(agent, "browser_snapshot", { tab: 100001 }), {
      timeout: 20_000,
    })
    .toContain(words)

/** The device's picker, opened from the docked tab `asks` of a page's chooser. */
const pickerOf = async (asks: Locator) => {
  const [picker] = await Promise.all([
    asks.page().waitForEvent("filechooser"),
    asks.getByRole("button", { name: "Choose from this device" }).click(),
  ])
  return picker
}

/** A Pane the window keeps, as `workspaces.list` says it. */
type Kept = {
  id: string
  kind: string
  args: { thread?: string | null } | null
}

/** The Panes the window keeps, on every workspace. */
async function keptPanes(): Promise<Kept[]> {
  const { workspaces } = (await window!.asWindow("workspaces.list")) as {
    workspaces: { columns: { panes: Kept[] }[] }[]
  }
  return workspaces
    .flatMap((one) => one.columns)
    .flatMap((column) => column.panes)
}

/** The browser Pane's ID among `panes`. */
const browserIn = (panes: Kept[]) =>
  panes.find(({ kind }) => kind === "browser.browser")!.id

/** Moves the browser Pane `side` of the first Pane `beside` takes, as the
 * window's `workspaces.move_pane` does. */
async function moveBrowser(
  beside: (pane: Kept) => boolean,
  side: string
): Promise<void> {
  const panes = await keptPanes()
  await window!.asWindow("workspaces.move_pane", {
    pane: browserIn(panes),
    place: { to: "beside", pane: panes.find(beside)!.id, side },
  })
}

/** The × of the Pane titled `title` in its Task's card, among its tabs:
 * how the Person closes a Pane in the new window. */
const closeInCard = (page: Page, title: string) =>
  page
    .locator("[data-next-card]")
    .getByRole("button", { name: `Close ${title}`, exact: true })

/** The tab titled `title`, docked on the Task's composer. */
const dockedNamed = (thread: Locator, title: string) =>
  thread.getByRole("group", { name: `Tab on arc: ${title}`, exact: true })

test("a page's file chooser in arc's tab asks over the picture: a row of arc's Files dropped there is the page's file, and Cancel cancels it (#3559); dropped on the picture, the page has it dropped there (#3610)", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(180_000)
  const {
    shown,
    browser,
    watched,
    at,
    arc: dir,
    folder,
    project,
  } = await watching()
  const agent = { dir }
  const tab = 100001
  put(arc!.disk(folder), { "notes.txt": "twelve bytes" })
  await agentSays(agent, "browser_navigate", { tab, to: `${at}/upload` })
  await expect(shown.locator('[data-tip="Upload · on arc"]')).toBeVisible()
  const reads = (words: string) => pageReads(agent, words)

  await watched.click({ position: { x: 160, y: 70 } })
  const asks = browser.getByRole("dialog", { name: /asks for a file$/ })
  const zone = asks.getByText("Drag a file here")
  await expect(zone).toBeVisible()
  await shot(shown, "act-chooser")
  // Kept with the run's traces, for the PR that changes how it looks.
  await shown.screenshot({ path: "test-results/browser-watch-chooser.png" })
  // A row of arc's Files, as Files' drag carries it.
  await zone.evaluate(
    (element, files) => {
      const data = new DataTransfer()
      data.setData("application/x-banda-paths", JSON.stringify(files))
      for (const kind of ["dragover", "drop"])
        element.dispatchEvent(
          new DragEvent(kind, {
            dataTransfer: data,
            bubbles: true,
            cancelable: true,
          })
        )
    },
    [{ project, path: join(folder, "notes.txt") }]
  )
  await expect(asks).toHaveCount(0)
  await reads("Got notes.txt 12")

  await watched.click({ position: { x: 160, y: 70 } })
  await asks.getByRole("button", { name: "Cancel" }).click()
  await expect(asks).toHaveCount(0)
  await reads("No file")

  // Dropped on the picture, low in the page, where its drop zone is:
  // the picture is ringed while the row is over it.
  const picture = watched.getByRole("img")
  const drag = (kind: string) =>
    picture.evaluate(
      (element, { kind, files }) => {
        const data = new DataTransfer()
        data.setData("application/x-banda-paths", JSON.stringify(files))
        const box = element.getBoundingClientRect()
        element.dispatchEvent(
          new DragEvent(kind, {
            dataTransfer: data,
            bubbles: true,
            cancelable: true,
            clientX: box.left + box.width / 2,
            clientY: box.bottom - 20,
          })
        )
      },
      { kind, files: [{ project, path: join(folder, "notes.txt") }] }
    )
  await drag("dragover")
  await expect(watched.locator("[data-over]")).toBeVisible()
  await shown.screenshot({ path: "test-results/browser-watch-dropping.png" })
  await drag("drop")
  await expect(watched.locator("[data-over]")).toHaveCount(0)
  await reads("Dropped notes.txt 12")
})

test("a file of the Person's device dropped on arc's tab reaches the page through the tab's own folder on arc, which the bar names; a file pasted where the page takes none is said in a toast (#3618)", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(180_000)
  const { shown, browser, watched, at, arc: dir } = await watching()
  const agent = { dir }
  const tab = 100001
  const reads = (words: string) => pageReads(agent, words)
  // Its pictures are the PR's: light, with the glass off, and still.
  writeFileSync(
    join(window!.dir, "config/look.toml"),
    'mode = "light"\n[desk]\nglass = false\n[motion]\noff = true\n'
  )
  await shown.setViewportSize({ width: 1440, height: 900 })
  await expect(shown.locator("html:not(.dark):not([data-glass])")).toHaveCount(
    1
  )
  await agentSays(agent, "browser_navigate", { tab, to: `${at}/upload` })
  await expect(shown.locator('[data-tip="Upload · on arc"]')).toBeVisible()

  // A file of the device, as a file manager's drag brings it, low in the
  // page where its drop zone is.
  const picture = watched.getByRole("img")
  for (const kind of ["dragover", "drop"])
    await picture.evaluate((element, kind) => {
      const data = new DataTransfer()
      data.items.add(new File(["hello"], "photo.png", { type: "image/png" }))
      const box = element.getBoundingClientRect()
      element.dispatchEvent(
        new DragEvent(kind, {
          dataTransfer: data,
          bubbles: true,
          cancelable: true,
          clientX: box.left + box.width / 2,
          clientY: box.bottom - 20,
        })
      )
    }, kind)
  await reads("Dropped photo.png 5")

  // The bar says where it is on arc, and that it goes with the tab.
  await browser.getByRole("button", { name: "Your files for this tab" }).click()
  const menu = shown.getByRole("menu")
  await expect(menu.getByText("photo.png")).toBeVisible()
  await expect(menu.getByText(/On arc, in .*browser-given/)).toBeVisible()
  await expect(menu.getByText("They go when the tab closes.")).toBeVisible()
  await settled(menu)
  await shown.screenshot({ path: "test-results/browser-watch-your-files.png" })
  await shown.keyboard.press("Escape")

  // The engine keeps the list: a window that starts again finds it (#3678).
  await shown.reload()
  await expect(watched).toHaveAttribute("data-watched", "live")
  await browser.getByRole("button", { name: "Your files for this tab" }).click()
  await expect(menu.getByText("photo.png")).toBeVisible()
  await shown.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // The page's chooser takes a file of the device too (#3678): chosen with
  // the device's own picker, or dropped on the docked tab.
  const asks = browser.getByRole("dialog", { name: /asks for a file$/ })
  const upload = async () => {
    await watched.click({ position: { x: 160, y: 70 } })
    await settled(asks)
  }
  await upload()
  await expect(
    asks.getByText("From Files on arc, or from this device")
  ).toBeVisible()
  await shown.screenshot({ path: "test-results/chooser-device-1440.png" })
  await shown.setViewportSize({ width: 728, height: 900 })
  await settled(asks)
  await shown.screenshot({ path: "test-results/chooser-device-728.png" })
  await shown.setViewportSize({ width: 1440, height: 900 })
  const picker = await pickerOf(asks)
  expect(picker.isMultiple()).toBe(false)
  await picker.setFiles({
    name: "chosen.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("chosen"),
  })
  await expect(asks).toHaveCount(0)
  await reads("Got chosen.txt 6")
  await upload()
  await asks.getByText("Drag a file here").evaluate((element) => {
    const data = new DataTransfer()
    data.items.add(new File(["dropped"], "dropped.txt"))
    for (const kind of ["dragover", "drop"])
      element.dispatchEvent(
        new DragEvent(kind, {
          dataTransfer: data,
          bubbles: true,
          cancelable: true,
        })
      )
  })
  await expect(asks).toHaveCount(0)
  await reads("Got dropped.txt 7")

  // Pasted into a page that takes no pasted file: the Person hears why.
  await watched.click({ position: { x: 160, y: 200 } })
  await watched
    .getByRole("textbox", { name: "Keys to the page" })
    .evaluate((element) => {
      const data = new DataTransfer()
      data.items.add(new File(["hi"], "shot.png", { type: "image/png" }))
      element.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData: data,
          bubbles: true,
          cancelable: true,
        })
      )
    })
  const toast = shown
    .locator("[data-sonner-toast]")
    .filter({ hasText: "This page took no pasted file." })
  await settled(toast)
  await expect(toast).toBeInViewport({ ratio: 1 })
  await shown.screenshot({ path: "test-results/browser-watch-unpasted.png" })
})

test("an address arc cannot open says why in plain words in place of the page, and stays in the row; Reload opens it once it is there (#2023)", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(180_000)
  const { shown, browser, watched, at } = await watching()
  // Its pictures are the PR's: light, with the glass off, and still.
  writeFileSync(
    join(window!.dir, "config/look.toml"),
    'mode = "light"\n[desk]\nglass = false\n[motion]\noff = true\n'
  )
  await shown.setViewportSize({ width: 1440, height: 900 })
  await expect(shown.locator("html:not(.dark):not([data-glass])")).toHaveCount(
    1
  )
  const address = browser.getByRole("textbox", { name: "Address" })
  const go = async (to: string) => {
    await address.fill(to)
    await address.press("Enter")
  }
  // The page says it, and no toast does. Its pictures leave out what the
  // window says of arc, in no network here (#3765).
  const picture = async (name: string) => {
    await expect(toastsOf(shown).getByText(/did not open|ERR_/)).toHaveCount(0)
    await shown.screenshot({
      path: `test-results/${name}.png`,
      style: "[data-sonner-toast] { display: none !important }",
    })
  }

  // Any other reason than those with words of their own has Chromium's
  // name under it.
  await go(`${at}/report`)
  const site = new URL(at).host
  await expect(watched.getByText(`${site} did not open on arc.`)).toBeVisible()
  await expect(watched.getByText("ERR_TOO_MANY_REDIRECTS")).toBeVisible()
  await picture("unopened-other-1440")

  // A server that is not started yet.
  const port = await deadPort()
  await go(`localhost:${port}`)
  const words = watched.getByText(
    `Nothing answers at localhost:${port} on arc.`
  )
  await expect(words).toBeVisible()
  await expect(address).toHaveValue(new RegExp(`localhost:${port}`))
  await picture("unopened-1440")
  await shown.setViewportSize({ width: 728, height: 900 })
  await settled(words)
  await picture("unopened-728")
  await shown.setViewportSize({ width: 1440, height: 900 })

  const late = createServer((_, answer) =>
    answer.setHeader("content-type", "text/html").end(page("Started"))
  )
  await new Promise<void>((done) => late.listen(port, "127.0.0.1", done))
  try {
    await watched.getByRole("button", { name: "Reload" }).click()
    await expect(words).toHaveCount(0)
    await expect(watched.getByRole("img", { name: "Started" })).toBeVisible()
  } finally {
    late.closeAllConnections()
    late.close()
  }

  // An address arc will not open, as a file's, says why in the page's
  // place, and no toast does; Back to the page lets it go (#4718).
  await go("file:///etc/hostname")
  const refused = browser.getByText(
    "arc opens only web pages. The address must start with http:// or https://."
  )
  await expect(refused).toBeVisible()
  await expect(browser.getByText("file:///etc/hostname")).toBeVisible()
  await expect(toastsOf(shown).getByText(/not an address/)).toHaveCount(0)
  // The Agent that drives the tab still shows over them, with its Stop.
  await expect(
    browser.getByRole("status", { name: `${TITLE} drives this tab` })
  ).toBeVisible()
  await picture("refused-1440")
  await shown.setViewportSize({ width: 728, height: 900 })
  await settled(refused)
  await picture("refused-728")
  await shown.setViewportSize({ width: 1440, height: 900 })
  await browser.getByRole("button", { name: "Back to the page" }).click()
  await expect(refused).toHaveCount(0)
  await expect(watched.getByRole("img", { name: "Started" })).toBeVisible()
})

test("a browser Pane shows a tab arc's Agent opened on arc, by itself beside its Task: its frames, arc's mark, the Agent's pill, and its docked tab on the Task's composer; closing the Pane stops watching, and Watch on the docked tab brings it back", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(180_000)
  const { shown, thread, browser, watched, at } = await watching()
  const picture = watched.getByRole("img", { name: "Pull requests" })
  await expect
    .poll(() => picture.evaluate((img: HTMLImageElement) => img.naturalWidth))
    .toBeGreaterThan(0)
  // The picture fills its place: the page is laid out for this Pane.
  const [box, place] = await Promise.all([
    picture.boundingBox(),
    watched.boundingBox(),
  ])
  expect(Math.abs(box!.width - place!.width)).toBeLessThan(2)
  expect(Math.abs(box!.height - place!.height)).toBeLessThan(2)

  // The tab row marks the machine by its icon, its name in the tooltip;
  // the address is whole, with arc's name at its end.
  const tab = browser.getByRole("tab", { name: "Pull requests" })
  await expect(tab).toHaveAttribute("data-tip", "Pull requests · on arc")
  await expect(tab.locator("[data-machine-icon]")).toHaveAttribute(
    "data-machine-icon",
    "server"
  )
  const address = browser.getByRole("textbox", { name: "Address" })
  await expect(address).toHaveValue(`${at.replace("http://", "")}/`)
  await expect(
    browser.getByTitle("This tab is open on arc").getByText("arc")
  ).toBeVisible()

  // The Agent reads the page: the pill names its Task and its step, and
  // the tab has the Agent's mark where its close button was.
  await agentSays({ dir: arc!.dir }, "browser_snapshot", { tab: 100001 })
  const pill = browser.getByRole("status", {
    name: `${TITLE} drives this tab`,
  })
  await expect(pill).toContainText("Reading the page")
  await expect(
    tab.getByRole("button", { name: "Stop the Agent in Pull requests" })
  ).toBeVisible()
  await expect(
    tab.getByRole("button", { name: "Close Pull requests on arc" })
  ).toHaveCount(0)
  // The Task's docked tab says the same of the tab, docked on its composer:
  // the page, arc, the step, Stop, and that a Pane shows it.
  const docked = dockedNamed(thread, "Pull requests")
  await expect(docked).toHaveAttribute("data-docked-tab", "drives")
  await expect(docked).toContainText("Reading the page")
  await expect(docked.locator("[data-machine-icon]")).toHaveAttribute(
    "data-machine-icon",
    "server"
  )
  await expect(docked.getByRole("button", { name: "Stop" })).toBeVisible()
  await expect(docked.getByRole("button", { name: "Watching" })).toBeVisible()
  // With the page's icon, as arc's list says it (#4343).
  await expect(docked.locator("img")).toHaveAttribute(
    "src",
    `data:image/svg+xml;base64,${Buffer.from(ICON).toString("base64")}`
  )
  await shot(shown, "card-built-drives")

  // Each frame was acked once drawn.
  const asked = (method: string) =>
    arc!.asked().filter((one) => one.method === method).length
  expect(asked("browser.watch")).toBeGreaterThan(0)
  await expect.poll(() => asked("browser.watched")).toBeGreaterThan(0)

  // The tab goes to another address and back: nothing closed, so nothing
  // says that it runs on there (#3765).
  for (const path of ["/next", "/"]) {
    await agentSays({ dir: arc!.dir }, "browser_navigate", {
      tab: 100001,
      to: `${at}${path}`,
    })
    await expect(address).toHaveValue(`${at.replace("http://", "")}${path}`)
  }
  await leftNothingRunning(shown)

  // Closing the Pane, by the × of its tab in the Task's card, stops
  // watching here: the tab lives on arc, and nothing streams while no
  // Pane shows it.
  await closeInCard(shown, "Pull requests").click()
  await expect(watched).toHaveCount(0)
  await expect(runsOn(shown)).toBeVisible()
  const acked = asked("browser.watched")
  await agentSays({ dir: arc!.dir }, "browser_navigate", {
    tab: 100001,
    to: `${at}/next`,
  })
  await shown.waitForTimeout(1000)
  expect(asked("browser.watched")).toBe(acked)

  // A reload of the window while the turn runs opens it not again by
  // itself: the device keeps which tabs did (#4316).
  await shown.reload()
  const reloaded = dockedNamed(thread, "Next page")
  await expect(reloaded).toHaveAttribute("data-docked-tab", "drives")
  await expect(
    reloaded.getByRole("button", { name: "Watch", exact: true })
  ).toBeVisible()
  await shown.waitForTimeout(1000)
  await expect(watched).toHaveCount(0)
  await shot(shown, "card-reloaded")

  // The docked tab follows the tab with no Pane watching it, and its Watch
  // brings it back, where the page is now; the Task keeps the focus.
  const next = dockedNamed(thread, "Next page")
  await next.getByRole("button", { name: "Watch", exact: true }).click()
  await expect(watched).toHaveAttribute("data-watched", "live")
  await expect(shown.locator('[data-tip="Next page · on arc"]')).toBeVisible()
  await expect(next.getByRole("button", { name: "Watching" })).toBeVisible()
  await expect(thread).toHaveAttribute("data-focused", "true")

  // More tabs of the Task: two docked tabs, and the rest in one line, which
  // opens them. A tab closed on arc takes its docked tab away.
  for (const path of ["issues", "actions", "settings"])
    await agentSays({ dir: arc!.dir }, "browser_open", { url: `${at}/${path}` })
  const dockedTabs = thread.locator("[data-docked-tab]")
  await expect(dockedTabs).toHaveCount(2)
  const more = thread.getByRole("button", { name: "2 more tabs on arc" })
  await expect(more).toHaveAttribute("aria-expanded", "false")
  // Each came beside the Task by itself, into the one Pane, and the one
  // opened last shows there.
  await expect(browser.getByRole("tab")).toHaveCount(4)
  await expect(
    dockedNamed(thread, "Settings").getByRole("button", { name: "Watching" })
  ).toBeVisible()
  await shot(shown, "card-built-many")
  // The tab the Agent left says none drives it, shown in the Pane, as its
  // docked tab does; its pill comes back with the Agent's next step there
  // (#4268).
  await browser.getByRole("tab", { name: "Next page" }).click()
  await expect(watched.getByRole("img", { name: "Next page" })).toBeVisible()
  await expect(pill).toHaveCount(0)
  await expect(
    browser.getByRole("tab", { name: "Next page" }).getByRole("button", {
      name: "Stop the Agent in Next page",
    })
  ).toHaveCount(0)
  await shot(shown, "pill-left-tab")
  await agentSays({ dir: arc!.dir }, "browser_snapshot", { tab: 100001 })
  await expect(pill).toContainText("Reading the page")
  await more.click()
  await expect(dockedTabs).toHaveCount(4)
  await agentSays({ dir: arc!.dir }, "browser_close", { tab: 100004 })
  await expect(dockedTabs).toHaveCount(3)
  await expect(
    thread.getByRole("button", { name: "1 more tab on arc" })
  ).toBeVisible()
})

test("the docked tab draws the page's icon and says Watching for the browser beside its Task, left or right of its Pane, and Watch while the tab shows on another workspace; after a reload the tab opens not again by itself (#4343, #4316, #4363)", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(180_000)
  const { shown, at } = await watching()
  await expect(shown.locator("[data-next-side]")).toBeVisible()
  const docked = dockedNamed(shown.locator("body"), "Pull requests")
  await expect(docked.getByRole("button", { name: "Watching" })).toBeVisible()
  // With the page's icon, as arc's list says it (#4343).
  await expect(docked.locator("img")).toHaveAttribute(
    "src",
    `data:image/svg+xml;base64,${Buffer.from(ICON).toString("base64")}`
  )
  await shot(shown, "card-next-beside")

  // Moved left of the Task's Pane, it is its neighbour still, which the
  // card draws as its tab: Watching.
  await moveBrowser(({ args }) => !!args?.thread, "left")
  await expect(docked.getByRole("button", { name: "Watching" })).toBeVisible()
  await shot(shown, "card-next-left")

  // Moved to the first workspace, beside its New Task, the tab shows
  // where the Person does not see it: the card offers Watch as the
  // window draws the move, with no step of the Agent's (#4369).
  await moveBrowser(
    ({ kind, args }) => kind === "agents.task" && !args?.thread,
    "right"
  )
  await expect(
    docked.getByRole("button", { name: "Watch", exact: true })
  ).toBeVisible()
  await shot(shown, "card-next-moved")
  await agentSays({ dir: arc!.dir }, "browser_navigate", {
    tab: 100001,
    to: `${at}/next`,
  })
  await expect(
    dockedNamed(shown.locator("body"), "Next page").getByRole("button", {
      name: "Watch",
      exact: true,
    })
  ).toBeVisible()
  await shot(shown, "card-next-elsewhere")

  // Its Pane closed and the window reloaded while the turn runs, the tab
  // opens not again by itself: the device keeps which did (#4316).
  await window!.asWindow("workspaces.close", {
    pane: browserIn(await keptPanes()),
  })
  await shown.reload()
  await expect(shown.locator("[data-next-side]")).toBeVisible()
  const reloaded = dockedNamed(shown.locator("body"), "Next page")
  await expect(reloaded).toHaveAttribute("data-docked-tab", "drives")
  await expect(
    reloaded.getByRole("button", { name: "Watch", exact: true })
  ).toBeVisible()
  await shown.waitForTimeout(1000)
  await expect(shown.locator("[data-watched]")).toHaveCount(0)
  await shot(shown, "card-next-reloaded")
})

test("the Person acts in arc's tab from the Pane and from the Task's card: a click and keys reach the page, the row takes it back, Stop and Let drive again, the site's answer, a handoff and its hand back, a new tab on arc and its close button", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(300_000)
  const { shown, thread, browser, watched, at, arc: dir } = await watching()
  const agent = { dir }
  const tab = 100001
  const reads = (words: string) => pageReads(agent, words)

  // A click in the picture is a click in the page, where it is there.
  await watched.click({ position: { x: 140, y: 70 } })
  await reads("Title: Merged")
  // The click gave the picture the focus: keys go to the page's field.
  await watched.click({ position: { x: 140, y: 160 } })
  await expect(
    browser.getByRole("textbox", { name: "Keys to the page" })
  ).toBeFocused()
  await shown.keyboard.type("Hi arc")
  await shown.keyboard.press("Backspace")
  await reads("Title: Typed Hi ar")

  // An input method's draft is the page's as it composes, where its
  // caret is, and what it composed takes its place; one that ends with
  // nothing leaves nothing (#2023). CDP composes in the window's own
  // field, as an input method of the Person's device does.
  const ime = await shown.context().newCDPSession(shown)
  const compose = (text: string) =>
    ime.send("Input.imeSetComposition", {
      text,
      selectionStart: text.length,
      selectionEnd: text.length,
    })
  await compose("にほ")
  await reads("Title: Typed Hi arにほ")
  await compose("にほん")
  await reads("Title: Typed Hi arにほん")
  await ime.send("Input.insertText", { text: "日本" })
  await reads("Title: Typed Hi ar日本")
  // A click ends a draft where it is, once.
  await compose("x")
  await reads("Title: Typed Hi ar日本x")
  await watched.click({ position: { x: 220, y: 160 } })
  await shown.keyboard.type("!")
  await reads("Title: Typed Hi ar日本x!")
  await compose("y")
  await reads("Title: Typed Hi ar日本x!y")
  await compose("")
  await shown.keyboard.type("?")
  await reads("Title: Typed Hi ar日本x!?")
  await ime.detach()

  // Over the picture the pointer has the shape the page asks for there,
  // as in any browser (#2023).
  /** The pointer's shape over the picture at `x`, `y` once it went there. */
  const shapeAt = async (x: number, y: number) => {
    await watched.hover({ position: { x, y } })
    const box = (await watched.boundingBox())!
    return () =>
      shown.evaluate(
        ([x, y]) => getComputedStyle(document.elementFromPoint(x!, y!)!).cursor,
        [box.x + x, box.y + y]
      )
  }
  await expect.poll(await shapeAt(140, 160)).toBe("text")
  await expect.poll(await shapeAt(140, 70)).toBe("default")

  // A wheel with Ctrl over the picture is the page's: the client around
  // it is not zoomed, as its default is cancelled (#4682).
  const wheels = await shown.evaluateHandle(() => {
    const seen: boolean[] = []
    document.addEventListener("wheel", (event) => {
      if (event.ctrlKey) seen.push(event.defaultPrevented)
    })
    return seen
  })
  await shown.keyboard.down("Control")
  await shown.mouse.wheel(0, -120)
  await shown.keyboard.up("Control")
  await expect.poll(() => wheels.jsonValue()).toEqual([true])

  // The address takes the tab elsewhere, and Back brings it back.
  const address = browser.getByRole("textbox", { name: "Address" })
  const host = at.replace("http://", "")
  /** Types `to` over the address, selected whole as it takes the focus. */
  const go = async (to: string) => {
    await address.click()
    await expect
      .poll(() =>
        address.evaluate(
          (input: HTMLInputElement) =>
            input.selectionEnd! - input.selectionStart! === input.value.length
        )
      )
      .toBe(true)
    await shown.keyboard.type(to)
    await shown.keyboard.press("Enter")
  }
  // Back and Forward are dimmed where the tab's history goes nowhere
  // (#3479).
  const back = browser.getByRole("button", { name: "Back" })
  const forward = browser.getByRole("button", { name: "Forward" })
  await expect(back).toBeDisabled()
  await go(`${host}/next`)
  await expect(shown.locator('[data-tip="Next page · on arc"]')).toBeVisible()
  await expect(back).toBeEnabled()
  await expect(forward).toBeDisabled()
  await back.click()
  await expect(address).toHaveValue(`${host}/`)
  await expect(forward).toBeEnabled()
  await expect(back).toBeDisabled()

  // The page asks in a dialog: the Pane draws it over the picture, and
  // the Person answers it there (#3502).
  await watched.click({ position: { x: 340, y: 70 } })
  const asked = browser.getByRole("dialog", { name: / says$/ })
  await expect(asked).toContainText("Your name?")
  const response = asked.getByRole("textbox", { name: "Response" })
  await expect(response).toBeFocused()
  await expect(response).toHaveValue("Ada")
  await shot(shown, "act-dialog")
  // Kept with the run's traces, for the PR that changes how it looks.
  await shown.screenshot({ path: "test-results/browser-watch-dialog.png" })
  await response.fill("Roma")
  await asked.getByRole("button", { name: "OK" }).click()
  await expect(asked).toHaveCount(0)
  await reads("Named Roma")

  // The page's own Copy button copies to this device (#3544): pasted in
  // the address, and the address left as it was.
  await watched.click({ position: { x: 340, y: 160 } })
  await expect
    .poll(() => window!.app.evaluate(({ clipboard }) => clipboard.readText()))
    .toBe("git clone arc")
  // The address takes the focus with its whole text selected, so the
  // first key replaces it, however soon it comes (#3602).
  /** Waits for the address's whole text to be selected. */
  const selectedWhole = () =>
    expect
      .poll(() =>
        address.evaluate(
          (input: HTMLInputElement) =>
            input.selectionStart === 0 &&
            input.selectionEnd === input.value.length
        )
      )
      .toBe(true)
  await expect(address).not.toBeFocused()
  await address.focus()
  await selectedWhole()
  await shown.keyboard.press("ControlOrMeta+V")
  await expect(address).toHaveValue("git clone arc")
  await shown.screenshot({ path: "test-results/browser-watch-copied.png" })
  await shown.keyboard.press("Escape")
  await expect(address).toHaveValue(`${host}/`)
  // So does a click, whose caret comes after the focus (#3623).
  await address.click()
  await selectedWhole()
  await shown.keyboard.press("Escape")

  // The Agent drives it: Stop stops it there, in the window's words,
  // until the Person lets it drive again. The Pane's pill and the Task's
  // card each have both, and say the same.
  const docked = dockedNamed(thread, "Pull requests")
  await agentSays(agent, "browser_snapshot", { tab })
  await browser
    .getByRole("status", { name: `${TITLE} drives this tab` })
    .getByRole("button", { name: `Stop ${TITLE} in this tab` })
    .click()
  const stopped = browser.getByRole("status", {
    name: `${TITLE} is stopped in this tab`,
  })
  await expect(stopped).toContainText(`Stopped ${TITLE}`)
  await expect(docked).toHaveAttribute("data-docked-tab", "stopped")
  await expect(docked).toContainText("Stopped")
  await shot(shown, "card-built-stopped")
  await docked.getByRole("button", { name: "Let drive again" }).click()
  await expect(stopped).toHaveCount(0)
  await agentSays(agent, "browser_snapshot", { tab })
  await docked.getByRole("button", { name: "Stop" }).click()
  await expect(stopped).toBeVisible()
  const refused = await agentCalls(agent, "browser_snapshot", { tab })
  expect(refused.isError).toBe(true)
  expect(refused.content[0].text).toContain(
    `The Person stopped you on tab ${tab}.`
  )
  await shot(shown, "act-stopped")
  await stopped.getByRole("button", { name: "Let drive again" }).click()
  await expect(stopped).toHaveCount(0)
  await agentSays(agent, "browser_snapshot", { tab })

  // A site the Agent may not use yet: the Task asks on the tab's card,
  // which is its one Question there, and so does the pill. Answered on
  // the card, the pill goes. *.localhost is this computer too, yet not
  // localhost, which never asks.
  await go(`${at.replace("127.0.0.1", "ask.localhost")}/`)
  await expect(address).toHaveValue(/^ask\.localhost/)
  const unasked = await agentCalls(agent, "browser_snapshot", { tab })
  expect(unasked.isError).toBe(true)
  const asks = browser.getByRole("status", {
    name: `${TITLE} asks to use ask.localhost`,
  })
  await expect(asks).toBeVisible()
  const question = thread.getByRole("group", {
    name: /Let this Task use ask\.localhost/,
  })
  await expect(question).toHaveCount(1)
  await expect(question).toHaveAttribute("data-docked-tab", "asks")
  await expect(question).toContainText(
    "Once is for this Task, until Banda restarts. Always and Deny are for every Agent on arc."
  )
  await shot(shown, "card-built-asks")
  await question.getByRole("button", { name: "Once" }).click()
  await expect(question).toHaveCount(0)
  await expect(asks).toHaveCount(0)
  await agentSays(agent, "browser_snapshot", { tab })

  // The Agent hands the tab over: the card says what is the Person's to
  // do, no Agent uses the tab meanwhile, and Done tells the Task.
  await agentSays(agent, "browser_handoff", { tab, why: "Sign in to GitHub" })
  const handed = browser.getByRole("status", {
    name: `${TITLE} handed this tab to you`,
  })
  await expect(handed).toContainText("Your turn. Sign in to GitHub.")
  expect((await agentCalls(agent, "browser_snapshot", { tab })).isError).toBe(
    true
  )
  // Its card says whose turn it is, with the Agent's reason, and hands
  // the tab back as the Pane's card does.
  const turn = dockedNamed(thread, "Sign in to GitHub")
  await expect(turn).toHaveAttribute("data-docked-tab", "handed")
  await expect(turn).toContainText("Your turn")
  await shot(shown, "card-built-handed")
  if (SHOTS) {
    writeFileSync(join(window!.dir, "config/look.toml"), 'mode = "light"\n')
    await expect(shown.locator("html")).not.toHaveClass(/dark/)
    await shot(shown, "card-built-light")
  }
  await turn.getByRole("button", { name: "Done — hand back" }).click()
  await expect(handed).toHaveCount(0)
  await expect(turn).toHaveCount(0)
  await expect(
    thread.getByText("Done: Sign in to GitHub. Carry on.")
  ).toBeVisible()
  await agentSays(agent, "browser_snapshot", { tab })

  // The new-tab button's menu lists arc's tab of the Project (#2739),
  // and offers no tab of the Mac's in a Pane of arc's Project.
  await browser.getByRole("button", { name: "Where to open a tab" }).click()
  const listed = shown.getByRole("group", { name: "Tabs on arc" })
  await expect(listed.getByRole("menuitem")).toHaveCount(1)
  await expect(
    shown.getByRole("menuitem", { name: "New tab", exact: true })
  ).toHaveCount(0)
  await shown.keyboard.press("Escape")
  await expect(listed).toHaveCount(0)

  // A new tab on arc, from a Pane that holds no tab of the Mac's: the
  // Person types its address, and its close button closes it on arc.
  await browser.getByRole("button", { name: "New tab on arc" }).click()
  await expect(browser.getByRole("tab")).toHaveCount(2)
  await expect(address).toBeFocused()
  await shown.keyboard.type(`${host}/next`)
  await shown.keyboard.press("Enter")
  const fresh = browser.getByRole("tab", { name: "Next page" })
  await expect(fresh).toHaveAttribute("data-tip", "Next page · on arc")
  expect(await agentSays(agent, "browser_tabs", {})).toContain("100002")
  // A tab shown again draws its last picture at once, and never says it
  // is getting the page; each tab's, back and forth (#4696).
  const live = browser.locator("[data-watched='live']")
  await expect(live).toBeVisible()
  // What the tab's place would paint, looked at before each paint.
  const getting = await shown.evaluateHandle(() => {
    const seen = { words: 0, done: false }
    const look = () => {
      const place = document.querySelector("[data-watched]")
      if (place?.textContent?.includes("Getting the page from")) seen.words++
      if (!seen.done) requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
    return seen
  })
  // The browser frees what it holds for no one, as it does by itself in
  // time: the kept pictures stay all the same (#4784).
  const heap = await shown.context().newCDPSession(shown)
  for (const each of [browser.getByRole("tab").first(), fresh]) {
    await heap.send("HeapProfiler.collectGarbage")
    await each.click()
    await expect(each).toHaveAttribute("aria-selected", "true")
    await expect(live).toBeVisible()
  }
  await heap.detach()
  const words = await getting.evaluate((seen) => {
    seen.done = true
    return seen.words
  })
  expect(words).toBe(0)
  await fresh.hover()
  const close = fresh.getByRole("button", { name: "Close Next page on arc" })
  await expect(close).toHaveAttribute("title", "Close tab on arc (Ctrl+W)")
  await close.click()
  await expect(browser.getByRole("tab")).toHaveCount(1)
  await expect
    .poll(() => agentSays(agent, "browser_tabs", {}))
    .not.toContain("100002")
  await leftNothingRunning(shown)
  // arc's Agent closes the last one, which its Pane says: that Pane
  // closed, nothing says it runs on there (#3936).
  await agentSays(agent, "browser_close", { tab })
  // In the browser's tile, which watches nothing now.
  const over = shown
    .locator("[data-tile]")
    .filter({ hasText: "This tab was closed on arc." })
  await expect(over).toBeVisible()
  // The Pane closes by the × of its tab in the Task's card.
  await closeInCard(shown, "Pull requests").click()
  await expect(over).toHaveCount(0)
  await leftNothingRunning(shown)
})

test("on a phone the Task's card opens arc's tab the whole screen, in the one Pane that watches arc's tabs; the way back leaves the tab open on arc, and Done — hand back goes back to the Task", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(300_000)
  const { arc: dir, at } = await watching()
  const agent = { dir }
  const tabs = () => agentSays(agent, "browser_tabs", {})

  // A phone: a browser 390 wide at arc's own door, where arc is the
  // machine it is on; the same Chromium as arc's, with a screen of its
  // own, as a watch streams only to a Pane that shows.
  phones = await chromium.launch({ executablePath: CHROMIUM! })
  const phone = await phones.newPage({
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    hasTouch: true,
    colorScheme: "dark",
  })
  await phone.goto(`http://127.0.0.1:${arc!.ports().to}/`)
  const pairing = phone.locator('[data-pairing="asked"]')
  await expect(pairing).toBeAttached()
  const code = (await pairing.getByLabel("Code").textContent())!
  arc!.banda("call", "network.allow", "--params", JSON.stringify({ code }))
  const list = phone.getByRole("complementary", { name: "Sidebar" })
  await expect(list).toBeAttached({ timeout: 30_000 })
  await expect(phone.locator("html")).toHaveAttribute("data-phone", "")
  await list.getByText(TITLE).click()

  // The Task has the tab's card, and no Pane came by itself: Watch opens
  // the tab, the whole screen.
  const thread = phone.getByRole("region", { name: TITLE, exact: true })
  const docked = thread.locator("[data-docked-tab]")
  await expect(docked).toHaveCount(1)
  const watched = phone.locator("[data-watched]")
  await expect(watched).toHaveCount(0)
  await shot(phone, "card-built-phone", { at: { x: 200, y: 400 } })
  await docked.getByRole("button", { name: "Watch" }).click()
  await expect(watched).toHaveAttribute("data-watched", "live")

  // The phone's keyboard covers the window's foot and resizes nothing:
  // the picture is fitted in what is left above it, and back (#5374).
  const foot = async () => {
    const box = await watched.getByRole("img").boundingBox()
    return box ? box.y + box.height : NaN
  }
  const keyboard = (height: number) =>
    phone.evaluate(`{
      Object.defineProperty(visualViewport, "height", {
        configurable: true,
        get: () => innerHeight - ${height},
      })
      visualViewport.dispatchEvent(new Event("resize"))
    }`)
  await expect.poll(foot).toBeGreaterThan(844 - 300)
  await keyboard(300)
  await expect.poll(foot).toBeLessThanOrEqual(844 - 300)
  await keyboard(0)
  await expect.poll(foot).toBeGreaterThan(844 - 300)

  // A page that asks for a file takes one of the phone's own (#3678),
  // where nothing is dragged.
  await agentSays(agent, "browser_navigate", {
    tab: 100001,
    to: `${at}/upload`,
  })
  await expect(phone.getByRole("textbox", { name: "Address" })).toHaveValue(
    /\/upload$/
  )
  await watched.getByRole("img").tap({ position: { x: 100, y: 70 } })
  const asks = phone.getByRole("dialog", { name: /asks for a file$/ })
  await expect(
    asks.getByText("arc keeps it until the tab closes.")
  ).toBeVisible()
  await settled(asks)
  await phone.screenshot({ path: "test-results/chooser-device-phone.png" })
  const picker = await pickerOf(asks)
  // A phone's picker covers the page, which reads hidden until it is back.
  const seen = (state: "hidden" | "visible") =>
    phone.evaluate((state) => {
      Object.defineProperty(document, "visibilityState", {
        configurable: true,
        get: () => state,
      })
      document.dispatchEvent(new Event("visibilitychange"))
    }, state)
  await seen("hidden")
  await phone.waitForTimeout(1_000)
  await picker.setFiles({
    name: "photo.jpg",
    mimeType: "image/jpeg",
    buffer: Buffer.from("photo"),
  })
  await seen("visible")
  await expect(asks).toHaveCount(0)
  await pageReads(agent, "Got photo.jpg 5")
  await agentSays(agent, "browser_navigate", { tab: 100001, to: `${at}/` })

  // The tab in front has its ×, which closes the Pane, never the tab:
  // arc still has it.
  const row = phone.getByRole("tablist")
  await row
    .locator("[data-shown=true]")
    .getByRole("button", { name: /^Close / })
    .click()
  await expect(watched).toHaveCount(0)
  await expect(docked).toHaveCount(1)
  expect(await tabs()).toContain("100001")

  // The Person goes from the tab to the Task by the pill, which leaves
  // the Pane open; the next tab's Watch shows it in that Pane, and no
  // second one opens.
  await docked.getByRole("button", { name: "Watch" }).click()
  await expect(watched).toHaveAttribute("data-watched", "live")
  await agentSays(agent, "browser_snapshot", { tab: 100001 })
  await phone
    .getByRole("status", { name: `${TITLE} drives this tab` })
    .getByTitle("Go to the Task")
    .click()
  await expect(thread).toBeVisible()
  await agentSays(agent, "browser_open", { url: `${at}/next` })
  await expect(docked).toHaveCount(2)
  await docked
    .filter({ hasText: "Next page" })
    .getByRole("button", { name: "Watch" })
    .click()
  await expect(phone.getByRole("textbox", { name: "Address" })).toHaveValue(
    /\/next$/
  )
  await expect(
    phone.locator("[data-tile]").filter({ has: watched })
  ).toHaveCount(1)

  // The Agent hands the first tab over. Its card opens it, and Done —
  // hand back there hands it back and goes back to the Task by itself.
  await row.getByRole("tab", { name: TITLE, exact: true }).click()
  await agentSays(agent, "browser_handoff", {
    tab: 100001,
    why: "Sign in to GitHub",
  })
  const turn = thread.locator('[data-docked-tab="handed"]')
  await expect(turn).toContainText("Your turn")
  await shot(phone, "card-built-phone-handed", { at: { x: 200, y: 400 } })
  await turn.getByRole("button", { name: "Open tab" }).click()
  const handed = phone.getByRole("status", {
    name: `${TITLE} handed this tab to you`,
  })
  await handed.getByRole("button", { name: "Done — hand back" }).click()
  await expect(watched).toHaveCount(0)
  await expect(
    thread.getByText("Done: Sign in to GitHub. Carry on.")
  ).toBeVisible()
  expect(await tabs()).toContain("100001")
})

test("beside an open window on its own machine an Agent's tab is the machine's: no page of the window loads it, and the Pane beside its Task draws it from its frames", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(180_000)
  site = createServer((_request, answer) => {
    answer.setHeader("content-type", "text/html")
    answer.end(page("Pull requests"))
  })
  await new Promise<void>((listening) =>
    site!.listen(0, "127.0.0.1", listening)
  )
  const at = `http://127.0.0.1:${(site.address() as AddressInfo).port}`

  window = await startWindow({ browser: true })
  const { app, page: shown } = window
  // The new window's first run is the first Arc's draft, on this machine:
  // its first message starts that Task.
  const composer = shown.getByRole("textbox", { name: "Message to Fake AI" })
  // The Task's own tile in its card, beside the Panes that come there.
  const thread = shown
    .locator("[data-next-card] [data-tile]")
    .filter({ has: composer })
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()

  // The window is open, and the tab is the machine's all the same
  // (slice 4): its id is no page's of the window, and no page loads.
  const opened = await agentSays(window, "browser_open", { url: `${at}/` })
  expect(opened).toMatch(/^Opened tab 100001\. /)
  expect(await agentAnswers(window, "browser_tabs", {})).toMatchObject([
    { id: 100001, title: "Pull requests", place: "machine", lent: false },
  ])
  const pages = () =>
    app.evaluate(
      ({ webContents }) =>
        webContents
          .getAllWebContents()
          .filter((contents) => contents.getType() === "webview").length
    )
  expect(await pages()).toBe(0)

  // It appears by itself beside the Task, drawn from its frames, with
  // its card on the Task's composer; the Person's Pane keeps the focus.
  const watched = shown.locator("[data-watched]")
  await expect(watched).toHaveAttribute("data-watched", "live")
  const picture = watched.getByRole("img", { name: "Pull requests" })
  await expect
    .poll(() => picture.evaluate((img: HTMLImageElement) => img.naturalWidth))
    .toBeGreaterThan(0)
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(
    thread.getByRole("group", { name: /^Tab on .+: Pull requests$/ })
  ).toBeVisible()
  expect(await pages()).toBe(0)
  await shot(shown, "one-road-own-machine")

  // The new-tab button's menu lists the Project's tabs on the machine,
  // whatever the Pane shows (#2739): from a new tab of the window's, the
  // list shows the machine's again.
  const tile = shown.locator(
    `[data-tile="${await shown
      .locator("[data-tile]")
      .filter({ has: watched })
      .getAttribute("data-tile")}"]`
  )
  await tile.getByRole("button", { name: "New tab", exact: true }).click()
  await expect(watched).toHaveCount(0)
  await tile.getByRole("button", { name: "Where to open a tab" }).click()
  await expect(
    shown.getByRole("menuitem", { name: /^New tab on / })
  ).toBeVisible()
  await shown.getByRole("menuitem", { name: "Pull requests" }).click()
  await expect(watched).toHaveAttribute("data-watched", "live")
  expect(await pages()).toBe(0)

  // The Agent reads it there, and closes it for everyone.
  expect(
    await agentSays(window, "browser_snapshot", { tab: 100001 })
  ).toContain("Title: Pull requests")
  await agentSays(window, "browser_close", { tab: 100001 })
  expect(await agentAnswers(window, "browser_tabs", {})).toEqual([])
})

test("on a machine with no window its Agent checks a Visual and shows it: the machine's browser lays the page out, in a Chromium with no profile", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(120_000)
  arc = newArc({ bare: true })
  lendChromium(join(arc.dir, "data"))
  stopArc = await arc.start()
  const folder = join(arc.code.arc, "banda")
  put(arc.disk(folder), { "README.md": "arc\n" })
  const project = JSON.parse(arc.banda("project", "add", folder)).ok
    .id as string
  arc.send(project, TITLE)
  await expect
    .poll(() => arc!.states(project).find(([one]) => one === TITLE)?.[1])
    .toBe("running")

  // No window is open on arc, nor anywhere: the check answers all the
  // same, with the page's height, its console and its picture.
  const html = `<!doctype html><div style="height:300px;background:#c00">Hi</div><script>console.error("boom")</script>`
  const said = await agentCalls({ dir: arc.dir }, "preview_visual", {
    html,
    width: 390,
    appearance: "dark",
  })
  expect(said.isError, said.content[0]?.text).toBeFalsy()
  const [text, picture] = said.content as {
    text?: string
    data?: string
    mimeType?: string
  }[]
  // The box and the 8px gutter above and below it.
  expect(JSON.parse(text!.text!)).toMatchObject({
    width: 390,
    height: 316,
    console: [{ level: "error", text: "boom" }],
  })
  expect(picture!.mimeType).toBe("image/png")
  const png = Buffer.from(picture!.data!, "base64")
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([390, 316])

  // It opened no tab, and the show takes the page.
  expect(await agentSays({ dir: arc.dir }, "browser_tabs", {})).toBe("[]")
  await agentSays({ dir: arc.dir }, "show_visual", {
    html,
    title: "A box",
    height: 300,
  })
})
