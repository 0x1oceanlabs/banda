/**
 * What opens under a line of an Arc's "Keeping an eye on" (#5626): a
 * call an App is asked says how often and through which App, and when it
 * answered last; one that gives no answer says since when, in grey; a
 * time says when it comes next. Each line has its own Stop, which ends
 * that wait alone. Its pictures are `next-arc-eye*.png`, wide, narrow and
 * at a phone's width, in the dark and the light.
 */
import { mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { expect, type Locator, test } from "@playwright/test"
import {
  addWork,
  agentCalls,
  call,
  passOf,
  pictures,
  send,
  sidebarOf,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

const WIDTHS = [1440, 728, 390]

/** An App with one call, `now`, which answers a price: its folder. From
 * the moment `falls`, it answers another. */
function pricesApp(inside: string, falls = Infinity): string {
  const app = join(inside, "prices")
  mkdirSync(app)
  writeFileSync(
    join(app, "app.toml"),
    [
      'id = "prices"',
      'name = "Prices"',
      'about = "Reads a price."',
      'version = "0.1.0"',
      "api = 1",
      'entry = "worker.mjs"',
      "",
    ].join("\n")
  )
  writeFileSync(
    join(app, "methods.json"),
    JSON.stringify({ now: { kind: "call", about: "The price now." } })
  )
  writeFileSync(
    join(app, "worker.mjs"),
    `export const methods = { now: () => ({ answer: { price: Date.now() < ${falls} ? 19 : 16 } }) }\n`
  )
  return app
}

/** Writes `set` into each wait on a call beneath `dir`, as a look would
 * have: what an App that answers the same each time never comes to. */
function marks(dir: string, set: string) {
  for (const store of stores(dir)) {
    const sql = new DatabaseSync(store, { timeout: 5000 })
    try {
      // A Project that never had a Task has no such table.
      if (
        sql
          .prepare("SELECT 1 FROM sqlite_master WHERE name = 'agents_waits'")
          .get()
      )
        sql.exec(`UPDATE agents_waits SET ${set} WHERE source = 'agents.call'`)
    } finally {
      sql.close()
    }
  }
}

/** Each store of a Project beneath `dir`. */
function stores(dir: string): string[] {
  return readdirSync(dir, { recursive: true, encoding: "utf8" })
    .filter((path) => path.endsWith("project.sqlite3"))
    .map((path) => join(dir, path))
}

test("a line of Keeping an eye on opens what the wait does, and its Stop ends that wait alone (#5626)", async () => {
  window = await startWindow()
  await addWork(window)
  window.banda("app", "install", pricesApp(join(window.dir, "root", "Work")))
  await send(window, "banda arc")
  const arc = { dir: await passOf(window) }
  call(window, "agents.make_arc", {
    task: threadNamed(window, "banda arc")!.id,
    arc: true,
  })
  const waits = async (ask: object) => {
    const set = await agentCalls(arc, "wait", ask)
    expect(set.isError, set.content[0].text).toBeFalsy()
  }
  await waits({
    every: "1h",
    call: "prices.now",
    to: "Price of the server in Helsinki: tell you the old price and the new one when it changes",
  })
  await waits({ every: "1d", at: "09:00", to: "Say what the day holds" })

  // Its answer was another thing three hours ago.
  marks(window.dir, "changed = COALESCE(looked, set_at) - 10800000")

  const { page } = window
  await sidebarOf(page).locator("[data-arc]").click()
  const eye = page.locator('[data-section="agents.desk.eye"]')
  // The panel is shut in a new window: its button opens it, named by
  // whether the Arc has a desk yet.
  const desk = page.getByRole("button", { name: /^Details/ })
  await desk.click()
  await expect(eye).toBeVisible()
  // It stands folded, and its head says how many (#5769).
  const head = eye.getByRole("button", { name: /^Keeping an eye on/ })
  await expect(head).toHaveAttribute("aria-expanded", "false")
  await expect(head).toHaveText(/ on\d$/)
  await head.click()
  // What it is told of other Tasks is on its desk too, and opens nothing.
  const lines = eye.locator("[data-eye]").filter({ hasNotText: "every Task" })
  await expect(lines).toHaveCount(2)
  await expect(
    eye.locator("[data-eye]", { hasText: "every Task" }).getByRole("button")
  ).toHaveCount(0)

  const price = lines.first()
  // Shut, its words are one line, cut where the card ends.
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.waitForTimeout(300)
  if (!(await eye.isVisible())) await desk.click()
  await expect(price.locator(".truncate").first()).toBeVisible()
  await pictures(window, "next-arc-eye-shut", [1440])

  // The call's line is what its Agent meant, not its method's name. It
  // opens how often, through which App, its last look and last change.
  await expect(price).toContainText("Price of the server in Helsinki")
  await expect(price).not.toContainText("prices.now")
  await price.getByRole("button").first().click()
  await expect(price.locator("dl")).toContainText(
    "Looksevery hour, through prices"
  )
  await expect(price.locator("dl")).toContainText("Last look")
  await expect(price.locator("dl")).toContainText("Last change")
  await expect(price.getByRole("button", { name: "Stop" })).toBeVisible()
  // A width that changes draws the desk anew, shut: each picture opens
  // it and the line again, as a Person would.
  const opened = async (line: Locator) => {
    await page.waitForTimeout(300)
    if (!(await eye.isVisible())) await desk.click()
    if (!(await line.locator("dl").isVisible()))
      await line.getByRole("button").first().click()
    await expect(line.locator("dl")).toBeVisible()
  }
  const shown = window
  const shots = async (name: string, line: Locator) => {
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 900 })
      await opened(line)
      await pictures(shown, name, [width])
    }
  }
  await shots("next-arc-eye", price)

  // It gives no answer: grey words under its line, and since when. A
  // third wait has the list read again.
  marks(window.dir, "failed = 3")
  await waits({ after: "5h", to: "Look at the release" })
  await expect(lines).toHaveCount(3)
  await opened(price)
  await expect(price).toContainText("no answer since")
  await expect(head).toHaveText(/1 of \d no answer$/)
  await expect(price.locator("dl")).not.toContainText("No answer")
  await expect(price.locator("dl")).not.toContainText("Last look")
  await shots("next-arc-eye-silent", price)

  // A time says when it comes next, and its Stop ends it alone.
  const later = lines.last()
  await opened(later)
  await expect(later.locator("dl")).toContainText("Next")
  await later.getByRole("button", { name: "Stop" }).click()
  await expect(lines).toHaveCount(2)
  await expect(price).toContainText("no answer since")
})

test("what a wait on a call saw wakes its Arc by a line that says what was watched, not its method (#5626)", async () => {
  // Its second look, a minute after the first, is the one that changes.
  test.setTimeout(240_000)
  window = await startWindow()
  await addWork(window)
  const falls = Date.now() + 45_000
  window.banda(
    "app",
    "install",
    pricesApp(join(window.dir, "root", "Work"), falls)
  )
  await send(window, "banda arc")
  const arc = { dir: await passOf(window) }
  call(window, "agents.make_arc", {
    task: threadNamed(window, "banda arc")!.id,
    arc: true,
  })
  // Not before it would fall within the first look.
  expect(Date.now()).toBeLessThan(falls - 15_000)
  const set = await agentCalls(arc, "wait", {
    every: "1m",
    call: "prices.now",
    to: "Price of the server in Helsinki: tell you the old price and the new one",
  })
  expect(set.isError, set.content[0].text).toBeFalsy()

  const { page } = window
  await sidebarOf(page).locator("[data-arc]").click()
  const line = page.locator("[data-next-card]").getByText(
    // What it watches, alone: no word of Banda's before it, and none of
    // the App's.
    /^Came by itself · \d.* · Price of the server in Helsinki$/
  )
  await expect(line).toBeVisible({ timeout: 150_000 })
  await pictures(window, "next-arc-eye-came", [1440, 728])
})
