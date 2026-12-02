/**
 * A browser Pane watches a machine's tab (ADR 0132, slice 2), and the
 * Person acts in it (slice 3): the Mac watches a tab arc's Agent opened
 * in arc's own Chromium, which has no window, on arc.ts's arc. Only where `BANDA_CHROMIUM` names Chrome for
 * Testing's headless shell as the engine fetches it,
 * `<folder>/<version>/chrome-headless-shell-<system>/chrome-headless-shell`,
 * on a system that lets its sandbox be: arc's engine takes that folder
 * for its own. With BANDA_E2E_SHOTS set to a folder, it leaves pictures.
 */
import { mkdirSync, symlinkSync } from "node:fs"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { join, resolve } from "node:path"
import { expect, test } from "@playwright/test"
import { type Arc, newArc, put, shot, withArc } from "./arc"
import { agentCalls, agentSays, type Window } from "./window"

const CHROMIUM = process.env.BANDA_CHROMIUM

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined
let site: Server | undefined

test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  site?.close()
  window = arc = stopArc = site = undefined
})

/** What arc's Agent is asked: it works on a call until it is told what
 * the call answered, and then on. */
const TITLE = "doing fetch pulls"

/** A page with a button and a field, each at a place a test knows: the
 * title says what the Person did there. */
const page = (title: string) =>
  `<!doctype html><title>${title}</title><meta name="viewport" content="width=device-width"><body style="margin:0;font:16px sans-serif"><button style="position:absolute;left:40px;top:40px;width:200px;height:60px" onclick="document.title='Merged'">Merge</button><input aria-label="Name" style="position:absolute;left:40px;top:140px;width:200px;height:40px" oninput="document.title='Typed '+this.value"><h1 style="padding:200px 24px 0">${title}</h1>`

/**
 * arc's Agent opens a tab on arc while the Mac's window shows its Task:
 * the window, the Task, the browser Pane that came by itself beside it,
 * and where the test's site is.
 */
async function watching() {
  site = createServer((request, answer) => {
    answer.setHeader("content-type", "text/html")
    answer.end(page(request.url === "/next" ? "Next page" : "Pull requests"))
  })
  await new Promise<void>((listening) =>
    site!.listen(0, "127.0.0.1", listening)
  )
  const at = `http://127.0.0.1:${(site.address() as AddressInfo).port}`

  // Its Chromium makes its sandbox's namespace itself.
  arc = newArc({ bare: true })
  mkdirSync(join(arc.dir, "data"), { recursive: true })
  symlinkSync(resolve(CHROMIUM!, "../../.."), join(arc.dir, "data/browser"))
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
  await shown
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("group", { name: "arc", exact: true })
    .getByText(TITLE)
    .click()
  const thread = shown.getByRole("region", { name: TITLE, exact: true })
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(composer).toBeVisible()

  // arc has no window, so its Agent's tab opens in arc's own Chromium;
  // its call answers in the Task while the Task is shown.
  const opened = await agentSays({ dir: arc.dir }, "browser_open", {
    url: `${at}/`,
  })
  expect(opened).toMatch(/^Opened tab 100001\. /)
  await composer.fill(`answered ${opened}`)
  await composer.press("Enter")

  // It appears by itself beside the Task, drawn from its frames, and the
  // Person's Pane keeps the focus.
  const watched = shown.locator("[data-watched]")
  await expect(watched).toHaveAttribute("data-watched", "live")
  const browser = shown.locator("[data-tile]").filter({ has: watched })
  await expect(thread).toHaveAttribute("data-focused", "true")
  return { shown, thread, browser, watched, at, arc: arc.dir }
}

test("a browser Pane shows a tab arc's Agent opened on arc, by itself beside its Task: its frames, arc's mark, the Agent's pill; closing the Pane stops watching, and Watch on the call's line brings it back", async () => {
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
  await expect(tab).toHaveAttribute("title", "Pull requests · on arc")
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
  await shot(shown, "watch-live")

  // Each frame was acked once drawn.
  const asked = (method: string) =>
    arc!.asked().filter((one) => one.method === method).length
  expect(asked("browser.watch")).toBeGreaterThan(0)
  await expect.poll(() => asked("browser.watched")).toBeGreaterThan(0)

  // Closing the Pane stops watching here: the tab lives on arc, and
  // nothing streams while no Pane shows it.
  await browser
    .getByRole("button", { name: "Close Pull requests", exact: true })
    .click()
  await expect(watched).toHaveCount(0)
  const acked = asked("browser.watched")
  await agentSays({ dir: arc!.dir }, "browser_navigate", {
    tab: 100001,
    to: `${at}/next`,
  })
  await shown.waitForTimeout(1000)
  expect(asked("browser.watched")).toBe(acked)

  // Watch, on the call's line, brings it back, where the page is now.
  const call = thread.getByText("Fetched https://pulls")
  await call.hover()
  await thread.getByRole("button", { name: "Watch" }).click()
  await expect(watched).toHaveAttribute("data-watched", "live")
  await expect(shown.getByTitle("Next page · on arc")).toBeVisible()
})

test("the Person acts in arc's tab from the Pane: a click and keys reach the page, the row takes it back, Stop and Let drive again, the site's answer on the pill, a handoff's card, a new tab on arc and its close button", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(300_000)
  const { shown, thread, browser, watched, at, arc: dir } = await watching()
  const agent = { dir }
  const tab = 100001
  /** What arc's Agent reads of the page, once it reads `words` there. */
  const reads = (words: string) =>
    expect
      .poll(() => agentSays(agent, "browser_snapshot", { tab }), {
        timeout: 20_000,
      })
      .toContain(words)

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
  await go(`${host}/next`)
  await expect(shown.getByTitle("Next page · on arc")).toBeVisible()
  await browser.getByRole("button", { name: "Back" }).click()
  await expect(address).toHaveValue(`${host}/`)

  // The Agent drives it: Stop stops it there, in the window's words,
  // until the Person lets it drive again.
  await agentSays(agent, "browser_snapshot", { tab })
  await browser
    .getByRole("status", { name: `${TITLE} drives this tab` })
    .getByRole("button", { name: `Stop ${TITLE} in this tab` })
    .click()
  const stopped = browser.getByRole("status", {
    name: `${TITLE} is stopped in this tab`,
  })
  await expect(stopped).toContainText(`Stopped ${TITLE}`)
  const refused = await agentCalls(agent, "browser_snapshot", { tab })
  expect(refused.isError).toBe(true)
  expect(refused.content[0].text).toContain(
    `The Person stopped you on tab ${tab}.`
  )
  await shot(shown, "act-stopped")
  await stopped.getByRole("button", { name: "Let drive again" }).click()
  await expect(stopped).toHaveCount(0)
  await agentSays(agent, "browser_snapshot", { tab })

  // A site the Agent may not use yet: the Task asks, and so does the
  // pill. Answered there, the Task's card closes itself. *.localhost is
  // this computer too, yet not localhost, which never asks.
  await go(`${at.replace("127.0.0.1", "ask.localhost")}/`)
  await expect(address).toHaveValue(/^ask\.localhost/)
  const unasked = await agentCalls(agent, "browser_snapshot", { tab })
  expect(unasked.isError).toBe(true)
  const asks = browser.getByRole("status", {
    name: `${TITLE} asks to use ask.localhost`,
  })
  await expect(asks).toBeVisible()
  const card = thread.getByRole("group", {
    name: /Let this Task use ask\.localhost/,
  })
  await expect(card).toBeVisible()
  await shot(shown, "act-site")
  await asks.getByRole("button", { name: "Once" }).click()
  await expect(asks).toHaveCount(0)
  await expect(card).toHaveCount(0)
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
  await shot(shown, "act-handoff")
  await handed.getByRole("button", { name: "Done — hand back" }).click()
  await expect(handed).toHaveCount(0)
  await expect(
    thread.getByText("Done: Sign in to GitHub. Carry on.")
  ).toBeVisible()
  await agentSays(agent, "browser_snapshot", { tab })

  // A new tab on arc, from a Pane that holds no tab of the Mac's: the
  // Person types its address, and its close button closes it on arc.
  await browser.getByRole("button", { name: "New tab on arc" }).click()
  await expect(browser.getByRole("tab")).toHaveCount(2)
  await expect(address).toBeFocused()
  await shown.keyboard.type(`${host}/next`)
  await shown.keyboard.press("Enter")
  const fresh = browser.getByRole("tab", { name: "Next page" })
  await expect(fresh).toHaveAttribute("title", "Next page · on arc")
  expect(await agentSays(agent, "browser_tabs", {})).toContain("100002")
  await fresh.hover()
  const close = fresh.getByRole("button", { name: "Close Next page on arc" })
  await expect(close).toHaveAttribute("title", "Close tab on arc (Ctrl+W)")
  await close.click()
  await expect(browser.getByRole("tab")).toHaveCount(1)
  await expect
    .poll(() => agentSays(agent, "browser_tabs", {}))
    .not.toContain("100002")
})
