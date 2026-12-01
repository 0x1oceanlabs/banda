/**
 * A browser Pane watches a machine's tab (ADR 0132, slice 2): the Mac
 * watches a tab arc's Agent opened in arc's own Chromium, which has no
 * window, on arc.ts's arc. Only where `BANDA_CHROMIUM` names Chrome for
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
import { agentSays, type Window } from "./window"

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

const page = (title: string) =>
  `<!doctype html><title>${title}</title><meta name="viewport" content="width=device-width"><body style="margin:0;font:16px sans-serif"><h1 style="padding:24px">${title}</h1><button>Merge</button>`

test("a browser Pane shows a tab arc's Agent opened on arc, by itself beside its Task: its frames, arc's mark, the Agent's pill; its close button stops watching, and Watch on the call's line brings it back", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  test.setTimeout(180_000)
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
  // the address is whole, read only, with arc's name at its end.
  const tab = browser.getByRole("tab", { name: "Pull requests" })
  await expect(tab).toHaveAttribute("title", "Pull requests · on arc")
  await expect(tab.locator("[data-machine-icon]")).toHaveAttribute(
    "data-machine-icon",
    "server"
  )
  const address = browser.getByRole("textbox", { name: "Address" })
  await expect(address).toHaveValue(`${at.replace("http://", "")}/`)
  await expect(address).toHaveAttribute("readonly", "")
  await expect(
    browser.getByTitle("This tab is open on arc").getByText("arc")
  ).toBeVisible()
  for (const name of ["Back", "Forward", "Reload"])
    await expect(browser.getByRole("button", { name })).toBeDisabled()

  // The Agent reads the page: the pill names its Task and its step, with
  // no Stop.
  await agentSays({ dir: arc.dir }, "browser_snapshot", { tab: 100001 })
  const pill = browser.getByRole("status", {
    name: `${TITLE} drives this tab`,
  })
  await expect(pill).toContainText("Reading the page")
  await expect(pill.getByRole("button", { name: /Stop/ })).toHaveCount(0)
  await expect(tab.getByLabel("An Agent drives this tab")).toBeVisible()
  await shot(shown, "watch-live")

  // A click reaches no page: a quiet line says so.
  await watched.click({ position: { x: 200, y: 200 } })
  await expect(
    browser.getByText("You can watch this tab. Acting in it comes later.")
  ).toBeVisible()

  // Each frame was acked once drawn.
  const asked = (method: string) =>
    arc!.asked().filter((one) => one.method === method).length
  expect(asked("browser.watch")).toBeGreaterThan(0)
  await expect.poll(() => asked("browser.watched")).toBeGreaterThan(0)

  // Its close button stops watching here: the tab lives on arc, and
  // nothing streams while no Pane shows it.
  await browser
    .getByRole("button", { name: "Stop watching Pull requests" })
    .click()
  await expect(watched).toHaveCount(0)
  const acked = asked("browser.watched")
  await agentSays({ dir: arc.dir }, "browser_navigate", {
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
