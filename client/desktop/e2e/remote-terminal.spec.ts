/**
 * arc's terminal on this device (ADR 0106, decision 4; the `terminal`
 * road), on arc.ts's arc, 40 ms away a round trip: its shell runs on arc
 * and this device only draws it. A key while arc is away is never sent,
 * and says so; the same shell comes back; a Pane restored while arc is
 * away finds its shell and gives it its size once arc is back; a public
 * link opens in this device's browser, and arc's own address says it is
 * arc's. A shell gone with Banda on arc says so, and starts no shell by itself
 * (the `ended` road); a program there holds no update here (the
 * `update-wait` road); and a path it prints opens arc's file (step 3c, the
 * `paths` road). The same-path job runs this spec with arc in a mount
 * namespace of its own (ci.yml's `same-path`). With BANDA_E2E_SHOTS set to
 * a folder, it leaves pictures of what it checks.
 */
import { existsSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  type Arc,
  leftNothingRunning,
  newArc,
  openedFromArc,
  put,
  runsOn,
  SHOTS,
  shot,
  withArc,
} from "./arc"
import { atDoor, openNew, read, toastsOf, type Window } from "./window"

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  window = arc = stopArc = undefined
})

/** The title of arc's Thread in its Project "banda". */
const TITLE = "Bench the terminal"

const sidebarOf = (page: Page) =>
  page.getByRole("complementary", { name: "Sidebar" })

/** arc's part of the sidebar: its label and what it holds. */
const arcOf = (page: Page) =>
  sidebarOf(page).getByRole("group", { name: "arc", exact: true })

/** The window, arc's Project "banda" and its Thread open, from arc's part
 * of the sidebar; arc's engine runs apart from the window's ssh, so a
 * link that goes leaves it, and its terminals, running. */
async function onArc() {
  arc = newArc({ latency: 40 })
  stopArc = await arc.start()
  const folder = join(arc.code.arc, "banda")
  put(arc.disk(folder), { "who.txt": "arc\n" })
  const project = JSON.parse(arc.banda("project", "add", folder)).ok
    .id as string
  arc.send(project, TITLE)
  await expect
    .poll(() => arc!.states(project).find(([one]) => one === TITLE)?.[1])
    .toBe("done")
  window = await withArc(arc, { old: true })
  const { page } = window
  await arcOf(page).getByText(TITLE).click()
  const thread = page.getByRole("region", { name: TITLE, exact: true })
  await expect(thread.getByText(`You said: ${TITLE}`)).toBeVisible()
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  return { page, thread, composer, project, folder }
}

/** A terminal on arc's Project from a new tile by its Thread: its screen,
 * running. */
async function terminalOn(page: Page, composer: Locator) {
  await composer.focus()
  await openNew(page, "Terminal")
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  return screen
}

/** Types `line` and runs it in the focused shell. */
async function run(page: Page, line: string) {
  await page.keyboard.type(line)
  await page.keyboard.press("Enter")
}

/** The Pill over arc's terminal, as the Tile that holds `screen` says it. */
const pillOf = (page: Page, screen: Locator) =>
  page
    .locator("section[data-tile]")
    .filter({ has: screen })
    .locator("[data-machine-pill] [role=status]")

/** What the terminal's shell has in `name`, in the Project's folder on
 * arc, once it is there: a shell's word about itself. */
const inFolder = (folder: string, name: string) =>
  read(arc!.disk(join(folder, name)))

test("arc's terminal opens on arc: hostname says arc, its header names arc, and a key echoes once arc has it", async () => {
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  const tile = page.locator("section[data-tile]").filter({ has: screen })
  await expect(tile.locator("header").first()).toContainText("arc")
  await screen.click()
  await run(page, "hostname; pwd; hostname > seen.txt; pwd > where.txt")
  await expect.poll(() => inFolder(folder, "seen.txt")).toBe("arc\n")
  await expect.poll(() => inFolder(folder, "where.txt")).toBe(`${folder}\n`)
  await shot(page, "terminal-arc")
  // On arc's disk, and nothing on this machine's at the same path.
  expect(existsSync(join(arc!.code.here, "banda", "seen.txt"))).toBe(false)
})

test("keys typed into arc's terminal go as they are typed, before the last one's answer, and land in the order typed (ADR 0124, SE8)", async () => {
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  // The first write's answer says arc runs them in the order sent.
  await run(page, "true > first.txt")
  await expect.poll(() => inFolder(folder, "first.txt")).toBe("")
  // A round trip of 300 ms, and a key each 20 ms: one write at a time
  // would carry the line in three or four.
  arc!.latency(300)
  const since = arc!.asked().length
  const line = "echo the quick brown fox jumps > typed.txt"
  await page.keyboard.type(line, { delay: 20 })
  await page.keyboard.press("Enter")
  await expect
    .poll(() => inFolder(folder, "typed.txt"))
    .toBe("the quick brown fox jumps\n")
  const writes = arc!
    .asked()
    .slice(since)
    .filter(({ method }) => method === "terminal.write")
  expect(writes.length).toBeGreaterThanOrEqual(8)
})

test("over a slow link a letter typed shows at once, ahead of arc, once arc sent one back; where the program sends none back nothing shows (#1242)", async () => {
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  await run(page, "true > first.txt")
  await expect.poll(() => inFolder(folder, "first.txt")).toBe("")
  // A round trip of 600 ms. The first letter waits for arc, which is the
  // link's measure; from then on what is typed shows before arc has it.
  arc!.latency(600)
  await page.keyboard.type("e")
  await page.waitForTimeout(2_500)
  await expect(screen).not.toHaveAttribute("data-ahead")
  // What it draws ahead, each time that changes: the letters as they are
  // typed, then fewer as arc sends each back, then none.
  await screen.evaluate((mount) => {
    const seen: string[] = []
    Object.assign(globalThis, { aheadSeen: seen })
    new MutationObserver(() => seen.push(mount.dataset.ahead ?? "")).observe(
      mount,
      { attributes: true, attributeFilter: ["data-ahead"] }
    )
  })
  const seen = () =>
    page.evaluate(() => (globalThis as { aheadSeen?: string[] }).aheadSeen!)
  const line = "cho ahead"
  await page.keyboard.type(line)
  if (SHOTS)
    await page.screenshot({ path: join(SHOTS, "terminal-echo-ahead.png") })
  await expect.poll(async () => (await seen()).at(-1)).toBe("")
  const drawn = (await seen()).filter(Boolean)
  expect(Math.max(...drawn.map((one) => one.length))).toBeGreaterThanOrEqual(4)
  for (const one of drawn) expect(line).toContain(one)
  // arc sent them back: nothing is ahead, and the line is as typed.
  await run(page, " > typed.txt")
  await expect.poll(() => inFolder(folder, "typed.txt")).toBe("ahead\n")

  // A program that sends nothing back, as a password prompt: nothing is
  // drawn for what it does not show.
  await run(page, "stty -echo")
  await page.waitForTimeout(1_500)
  await page.keyboard.type("echo secret > quiet.txt")
  await page.waitForTimeout(300)
  await expect(screen).not.toHaveAttribute("data-ahead")
  await page.keyboard.press("Enter")
  await expect.poll(() => inFolder(folder, "quiet.txt")).toBe("secret\n")
})

test("the terminal's key, from arc's Thread, opens arc's terminal", async () => {
  const { page, composer, folder } = await onArc()
  await composer.focus()
  await page.keyboard.press("Control+Alt+Enter")
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await run(page, "hostname > keyed.txt")
  await expect.poll(() => inFolder(folder, "keyed.txt")).toBe("arc\n")
})

test("arc's terminal hears its new size when the Tile changes", async () => {
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  const badge = page.getByRole("status", { name: "Zoom" })
  const cols = async (name: string) => {
    await expect(badge).toBeHidden()
    await run(page, `tput cols > ${name}`)
    await expect.poll(() => inFolder(folder, name)).toMatch(/^\d+\n$/)
    return Number(inFolder(folder, name))
  }
  const before = await cols("before.txt")
  await page.keyboard.press("Control+Equal")
  await page.keyboard.press("Control+Equal")
  await expect(badge).toHaveText("125%")
  expect(await cols("after.txt")).toBeLessThan(before)
})

test("a key while arc is away says it was not sent and goes nowhere; arc back, the same shell runs on", async () => {
  // A silent link is ended in about 15 s, as its hold's pings go
  // unanswered, and comes back after its waits.
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  // A full screen, so the picture shows the prompt stays in view.
  await run(page, "seq 1 200; echo $$; echo $$ > before.pid")
  await expect.poll(() => inFolder(folder, "before.pid")).toMatch(/^\d+\n$/)
  const pid = inFolder(folder, "before.pid")

  const canvas = screen.locator("canvas").first()
  const drawn = () => canvas.evaluate((one: HTMLCanvasElement) => one.height)
  const rowsBefore = await drawn()
  arc!.blackhole(true)
  await expect.poll(() => arc!.applies()?.hole).toBe(true)
  const pill = pillOf(page, screen)
  await expect(pill).toHaveText("arc is away", { timeout: 60_000 })
  await screen.click()
  await run(page, "echo typed > away.txt")
  const foot = screen
    .locator("..")
    .getByText("arc is away: your typing was not sent.")
  await expect(foot).toBeVisible()
  await expect(foot.locator("..")).toHaveAttribute(
    "title",
    "What was typed before arc went away may still arrive once it is back."
  )
  // The band of the pill came out of the screen, which drew itself anew
  // to fit, so its last rows stay above the Tile's edge.
  await expect.poll(drawn).toBeLessThan(rowsBefore)
  await shot(page, "terminal-arc-away", { toasts: true })

  arc!.blackhole(false)
  await expect(pill).toHaveCount(0, { timeout: 90_000 })
  await expect(foot).toHaveCount(0)
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await run(page, "echo $$; echo $$ > after.pid")
  await expect.poll(() => inFolder(folder, "after.pid")).toBe(pid)
  await shot(page, "terminal-arc-back")
  // What was refused never lands by itself, and no pill is left.
  await page.waitForTimeout(1_000)
  expect(existsSync(arc!.disk(join(folder, "away.txt")))).toBe(false)
})

test("a terminal closed on arc, in no network of this machine's, says its shell runs on there and how to change that, and the window asks arc nothing of it (ADR 0182)", async () => {
  test.skip(atDoor(), "a tab reaches arc only once arc is in this network")
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  // It took the place of an empty tile, which ran nothing (#3936).
  await leftNothingRunning(page)
  await screen.click()
  await run(page, "echo $$ > shell.pid")
  await expect.poll(() => inFolder(folder, "shell.pid")).toMatch(/^\d+\n$/)
  const shell = inFolder(folder, "shell.pid")!.trim()
  const runs = () => existsSync(`/proc/${shell}`)
  expect(runs()).toBe(true)

  arc!.blackhole(true)
  const tile = page.locator("section[data-tile]").filter({ has: screen })
  await expect(pillOf(page, screen)).toHaveText("arc is away", {
    timeout: 60_000,
  })
  await tile
    .getByRole("button", { name: /^Close / })
    .first()
    .click()
  await expect(tile).toHaveCount(0)
  await expect(runsOn(page)).toHaveText(
    "Still running on arc: it is not in your network. Add it in Settings → Machines."
  )
  await shot(page, "close-while-away", { toasts: true })
  // Still away, the shell runs on there.
  expect(runs()).toBe(true)

  // Back, the window says nothing of it to arc, and no pill counts it:
  // the word goes engine to engine, which this arc, in no network of
  // this machine's, never hears, as the toast said. The engine's road is
  // held by engine/tests/panes.rs and the trial on two machines.
  arc!.blackhole(false)
  await expect(page.locator("[data-machine-pill=arc]")).toHaveCount(0, {
    timeout: 60_000,
  })
  await page.waitForTimeout(2_000)
  const closes = arc!.asked().filter((one) => one.method === "terminal.close")
  expect(closes).toEqual([])
})

test("a key refused in a stall that ends on the same connection stops being said, and the shell takes the next key", async () => {
  test.setTimeout(120_000)
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  // A key after a quiet spell pings first, and is refused in 3 s; a hole
  // this short leaves ssh's connection standing, so no snapshot comes.
  await page.waitForTimeout(5_500)
  arc!.blackhole(true)
  await expect.poll(() => arc!.applies()?.hole).toBe(true)
  await run(page, "echo typed > stalled.txt")
  const refused = screen
    .locator("..")
    .getByText("arc is away: your typing was not sent.")
  await expect(refused).toBeVisible({ timeout: 10_000 })
  arc!.blackhole(false)
  await expect(refused).toHaveCount(0, { timeout: 15_000 })
  await expect(pillOf(page, screen)).toHaveCount(0)
  await screen.click()
  await run(page, "hostname > next.txt")
  await expect.poll(() => inFolder(folder, "next.txt")).toBe("arc\n")
  expect(existsSync(arc!.disk(join(folder, "stalled.txt")))).toBe(false)
})

test("opened while arc is away and pressed on, arc back with no shell: the words go and Start a shell can be pressed", async () => {
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, composer, folder } = await onArc()
  arc!.blackhole(true)
  await expect.poll(() => arc!.applies()?.hole).toBe(true)
  await expect(
    page.locator("[data-machine-pill] [role=status]").first()
  ).toHaveText("arc is away", { timeout: 60_000 })
  await composer.focus()
  await page.keyboard.press("Control+Alt+Enter")
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(pillOf(page, screen)).toHaveText("arc is away", {
    timeout: 60_000,
  })
  await screen.click()
  await page.keyboard.press("KeyA")
  const refused = screen
    .locator("..")
    .getByText("arc is away: your typing was not sent.")
  await expect(refused).toBeVisible()

  arc!.blackhole(false)
  await expect(pillOf(page, screen)).toHaveCount(0, { timeout: 90_000 })
  await expect(screen).toHaveAttribute("data-state", "none", {
    timeout: 30_000,
  })
  await expect(refused).toHaveCount(0)
  await shot(page, "terminal-no-shell")
  await page.getByRole("button", { name: "Start a shell" }).click()
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await run(page, "hostname > started.txt")
  await expect.poll(() => inFolder(folder, "started.txt")).toBe("arc\n")
})

test("a terminal restored while arc is held, then arc back: the same shell, and it takes the new size", async () => {
  test.skip(atDoor(), "it starts the desktop's window again; a tab reloads")
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  await run(page, "echo $$ > before.pid; tput cols > before.cols")
  await expect.poll(() => inFolder(folder, "before.cols")).toMatch(/^\d+\n$/)
  const pid = inFolder(folder, "before.pid")
  const was = Number(inFolder(folder, "before.cols"))

  arc!.blackhole(true)
  const { dir } = window!
  await page.evaluate(() => localStorage.removeItem("banda.starts"))
  await window!.app.close()
  window = await withArc(arc!, { old: true, dir })
  const again = window.page
  const restored = again.getByRole("region", { name: "Terminal screen" })
  await expect(pillOf(again, restored)).toHaveText("arc is away", {
    timeout: 60_000,
  })
  await expect(restored).toHaveAttribute("data-state", "starting")
  // Its size changes while arc cannot hear it.
  await restored.click()
  await again.keyboard.press("Control+Equal")
  await again.keyboard.press("Control+Equal")

  arc!.blackhole(false)
  await expect(pillOf(again, restored)).toHaveCount(0, { timeout: 90_000 })
  await expect(restored).toHaveAttribute("data-state", "running", {
    timeout: 30_000,
  })
  await restored.click()
  await run(again, "echo $$ > after.pid; tput cols > after.cols")
  await expect.poll(() => inFolder(folder, "after.pid")).toBe(pid)
  await expect
    .poll(() => Number(inFolder(folder, "after.cols")))
    .toBeLessThan(was)
})

test("Banda restarted on arc: the terminal says its shell ended with Banda, starts nothing by itself, and New shell here starts one on arc", async () => {
  // The desktop asks arc's own `banda` by ssh; a tab has arc's door alone,
  // and a stopped Banda there is away to it.
  test.skip(atDoor(), "only the desktop tells a stopped Banda from an away arc")
  test.setTimeout(SHOTS ? 300_000 : 180_000)
  const { page, composer, folder } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  await run(page, "sleep 600 & echo $$ > before.pid")
  await expect.poll(() => inFolder(folder, "before.pid")).toMatch(/^\d+\n$/)
  const pid = inFolder(folder, "before.pid")

  arc!.banda("stop", "--force")
  await stopArc!()
  stopArc = undefined
  const pill = pillOf(page, screen)
  await expect(pill).toContainText("Banda is stopped on arc", {
    timeout: 60_000,
  })
  await arcOf(page).getByRole("button", { name: "Start" }).click()
  await expect(pill).toHaveCount(0, { timeout: 60_000 })
  await expect(screen).toHaveAttribute("data-state", "restarted", {
    timeout: 30_000,
  })
  const foot = page
    .locator("section[data-tile]")
    .filter({ has: screen })
    .getByRole("status")
    .filter({ hasText: "ended with Banda" })
  await expect(foot).toContainText("Its shell ended with Banda on arc")
  await shot(page, "ended-restarted")
  // It says so and waits: a shell starts only as the Person asks.
  await page.waitForTimeout(1_000)
  await expect(screen).toHaveAttribute("data-state", "restarted")

  await foot.getByRole("button", { name: "New shell here" }).click()
  await expect(screen).toHaveAttribute("data-state", "running", {
    timeout: 30_000,
  })
  // The keys go to the new shell at once, with no click on it first.
  await run(page, "hostname > again.txt; echo $$ > after.pid")
  await expect.poll(() => inFolder(folder, "again.txt")).toBe("arc\n")
  await expect.poll(() => inFolder(folder, "after.pid")).toMatch(/^\d+\n$/)
  expect(inFolder(folder, "after.pid")).not.toBe(pid)
  await expect(foot).toHaveCount(0)
})

test("paths: a path arc's terminal prints opens arc's file at its line; Ctrl and the menu offer no app of this computer's", async () => {
  test.skip(atDoor(), "the apps of this computer are the desktop's to offer")
  const { page, composer, folder } = await onArc()
  put(arc!.disk(folder), {
    "src/a.ts": Array.from({ length: 14 }, (_, n) => `// ${n + 1}\n`).join(""),
  })
  await window!.app.evaluate(({ shell }) => {
    const opened: string[] = []
    ;(globalThis as { outside?: string[] }).outside = opened
    shell.openPath = async (path) => {
      opened.push(path)
      return ""
    }
  })
  const screen = await terminalOn(page, composer)
  await screen.click()
  await run(page, "clear; printf 'src/a.ts:12\\n'; : > printed")
  await expect.poll(() => inFolder(folder, "printed")).toBe("")
  const canvas = screen.locator("canvas").first()
  const at = { x: 24, y: 8 }
  // The hint names no app: Ctrl does nothing more here.
  await canvas.hover({ position: at })
  await expect(canvas).toHaveAttribute(
    "title",
    `${join(folder, "src/a.ts")}\nClick to open in Banda`
  )
  const box = await canvas.boundingBox()
  await shot(page, "path-in-arc-terminal", {
    at: { x: box!.x + at.x, y: box!.y + at.y },
    toasts: true,
  })
  await canvas.click({ button: "right", position: at })
  const menu = page.getByRole("menu", { name: "Terminal" })
  await expect(
    menu.getByRole("menuitem", { name: "Open in Banda" })
  ).toBeVisible()
  await expect(
    menu.getByRole("menuitem", { name: "Open in its app" })
  ).toHaveCount(0)
  await page.keyboard.press("Escape")

  await canvas.click({ position: at, modifiers: ["Control"] })
  const file = page.getByRole("region", { name: "a.ts", exact: true })
  await expect(file.locator("[data-lit-line]")).toHaveAttribute(
    "data-lit-line",
    "12"
  )
  await expect(file.locator('[data-line="12"]').first()).toHaveText("// 12")
  await shot(page, "path-from-arc-terminal-opened")
  expect(
    await window!.app.evaluate(
      () => (globalThis as { outside?: string[] }).outside
    )
  ).toEqual([])
})

test("a public link opens in this device's browser; arc's localhost opens here through a forward of arc's port, and says so; a page that answers to arc's port opens with that port here, the same or not at all; with arc away it says that at once", async () => {
  test.skip(atDoor(), "a link opens by the desktop's shell; a tab's in a tab")
  test.setTimeout(180_000)
  const { page, composer, folder } = await onArc()
  // A dev server on arc. A test's arc is this computer, so its port is
  // taken here, and the forward takes the next free one.
  const served = createServer((_, response) => response.end("arc's page"))
  await new Promise<void>((done) => served.listen(0, "127.0.0.1", done))
  const { port } = served.address() as AddressInfo
  arc!.serves(port)
  // A port of arc's nothing has here: a sign-in's page answers to it.
  const spare = createServer()
  await new Promise<void>((done) => spare.listen(0, "127.0.0.1", done))
  const back = (spare.address() as AddressInfo).port
  await new Promise((done) => spare.close(done))
  arc!.serves(back)
  // Short, so each stays on a row of its own.
  const signIn = (to: number) =>
    `http://e.test/?redirect_uri=http://127.0.0.1:${to}`
  await window!.app.evaluate(({ shell }) => {
    const opened: string[] = []
    ;(globalThis as { linkOpens?: string[] }).linkOpens = opened
    shell.openExternal = async (url) => {
      opened.push(url)
    }
  })
  const screen = await terminalOn(page, composer)
  await screen.click()
  await run(
    page,
    `clear; printf 'http://example.test/page\\nhttp://localhost:${port}/hello\\n${signIn(back)}\\n${signIn(port)}\\n'; : > printed`
  )
  await expect.poll(() => inFolder(folder, "printed")).toBe("")
  const canvas = screen.locator("canvas").first()
  const rowY = 8
  const row2Y = 26
  const row3Y = 44
  const row4Y = 62
  await canvas.hover({ position: { x: 24, y: rowY } })
  await expect(canvas).toHaveAttribute("title", /\nOpens in this /)
  await canvas.click({ position: { x: 24, y: rowY }, modifiers: ["Control"] })
  await expect
    .poll(() =>
      window!.app.evaluate(
        () => (globalThis as { linkOpens?: string[] }).linkOpens
      )
    )
    .toEqual(["http://example.test/page"])

  // The menu offers this device's browser, and no Banda.
  await canvas.click({ button: "right", position: { x: 24, y: rowY } })
  const menu = page.getByRole("menu", { name: "Terminal" })
  await expect(
    menu.getByRole("menuitem", { name: /^Open in this .+'s browser$/ })
  ).toBeVisible()
  await expect(
    menu.getByRole("menuitem", { name: "Open in Banda" })
  ).toHaveCount(0)
  await page.keyboard.press("Escape")

  // arc's own address opens here as any page does, once the Person
  // clicks it (ADR 0120, decision 2).
  await canvas.hover({ position: { x: 24, y: row2Y } })
  await expect(canvas).toHaveAttribute("title", /\nOpens in this /)
  await canvas.click({ position: { x: 24, y: row2Y } })
  const { toast, here } = await openedFromArc(page, port)
  expect(here).toBeGreaterThan(port)
  await shot(page, "terminal-localhost-opens", { toasts: true })
  const opens = () =>
    window!.app.evaluate(
      () => (globalThis as { linkOpens?: string[] }).linkOpens
    )
  expect(await opens()).toEqual([
    "http://example.test/page",
    `http://localhost:${here}/hello`,
  ])
  // What answers there is arc's server.
  const answer = await fetch(`http://127.0.0.1:${here}/hello`)
  expect(await answer.text()).toBe("arc's page")

  // A second click asks no second forward: the same port.
  await expect(toast).toBeVisible()
  // Not a double click, which picks the word.
  await page.waitForTimeout(700)
  await canvas.click({ position: { x: 24, y: row2Y } })
  await expect.poll(async () => (await opens())?.length).toBe(3)
  expect((await opens())![2]).toBe(`http://localhost:${here}/hello`)

  // A public page that answers to arc's own port, as Codex's sign-in
  // does: that port opens here first, the same, and then the page (ADR
  // 0120, decision 3).
  await page.waitForTimeout(700)
  await canvas.click({ position: { x: 24, y: row3Y } })
  await expect.poll(async () => (await opens())?.length).toBe(4)
  // It opens only once that port listens here, the same.
  expect((await opens())![3]).toBe(signIn(back))
  // Taken here, the next port is no use to a page that names it.
  await page.waitForTimeout(700)
  await canvas.click({ position: { x: 24, y: row4Y } })
  await expect(
    toastsOf(page).getByText(
      new RegExp(
        `^Port ${port} is taken on this .+: sign in with a code instead\\.$`
      )
    )
  ).toBeVisible()
  await shot(page, "sign-in-port-taken", { toasts: true })
  expect(await opens()).toHaveLength(4)

  // arc away: nothing waits, and nothing opens.
  arc!.blackhole(true)
  await expect(pillOf(page, screen)).toHaveText("arc is away", {
    timeout: 60_000,
  })
  await canvas.click({ position: { x: 24, y: row2Y } })
  await expect(
    toastsOf(page).getByText(`arc is away: localhost:${port} did not open.`)
  ).toBeVisible()
  expect(await opens()).toHaveLength(4)
  await new Promise((done) => served.close(done))
})

test("arc in a black hole: the pill shows within the hold's time, and a key says so without hanging", async () => {
  test.setTimeout(180_000)
  const { page, composer } = await onArc()
  const screen = await terminalOn(page, composer)
  await screen.click()
  arc!.blackhole(true)
  await expect.poll(() => arc!.applies()?.hole).toBe(true)
  // A quiet link: the key waits for the ping's answer, or the hold
  // that ends the forward, whichever comes first (ADR 0106, #1223).
  const typed = Date.now()
  await page.keyboard.press("KeyA")
  const pill = pillOf(page, screen)
  // The hold's two pings unanswered, 5 s each, and the key's ping's 3 s.
  await expect(pill).toHaveText("arc is away", { timeout: 40_000 })
  await expect(
    screen
      .locator("..")
      .getByText(/your typing (was not sent|may have gone through)/)
  ).toBeVisible()
  expect(Date.now() - typed).toBeLessThan(40_000)
  arc!.blackhole(false)
  await expect(pill).toHaveCount(0, { timeout: 90_000 })
})
