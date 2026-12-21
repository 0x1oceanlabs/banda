/**
 * How soon a tiling key is drawn (ADR 0088, decision 11; the plan's
 * §8.11): on the Strip motion.spec.ts measures, three terminals and a
 * browser Pane, each kind of tiling key is pressed, with the engine near
 * and with every word it says 150 ms late, as a host far away
 * (`startWindow({ old: true, latency })`).
 *
 * For each key the probe takes the time from the key to the Tiling's
 * commit of what it changed, and the frames that began meanwhile
 * (motion-probe.ts): a key committed before the next frame begins is
 * drawn in it. It counts React's drawings of the Tiles and the widgets
 * for each key too, as motion.spec.ts does, so a reconcile that draws
 * again shows. Once each phase is over, the Strips drawn are the
 * engine's arrangement: no prediction is left behind.
 *
 * The numbers go to test-results/keys.json and keys.md.
 */
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { execFileSync } from "node:child_process"
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import { install, read, reset, type Reading, STILL_BAR } from "./motion-probe"
import { keysOf } from "./motion-report"
import {
  busy,
  cardTask,
  firstThread,
  FREE,
  layoutOf,
  loadACore,
  newTerminal,
  newTile,
  openNew,
  pressAtOnce,
  projectId,
  read as fileText,
  startWindow,
  TEN_KEYS,
  type Window,
} from "./window"

let window: Window
let site: Server | undefined

test.afterEach(async () => {
  await window?.close()
  site?.close()
})

/** A column as the engine keeps it, of what this spec compares. */
type Kept = {
  id: string
  panes: { id: string }[]
  width?: string
  full?: boolean
}

/** Every workspace, as the engine's `workspaces.list` answers, through the
 * Person's `banda call`. */
function arrangedOf(window: Window): { id: string; columns: Kept[] }[] {
  return JSON.parse(window.banda("call", "workspaces.list")).ok.workspaces
}

/** A width's share in hundredths, as `share` in model.ts reads it. */
function hundredths(width: string): number {
  const [top, bottom = "1"] = width.split("/")
  return Math.round((Number(top) / Number(bottom)) * 100)
}

/**
 * Where the Strips drawn differ from the engine's arrangement: each
 * workspace by its ID, each column by its ID and its Tiles, top down,
 * and its share of the Strip where the engine gives it one. None once
 * the window draws what the engine keeps.
 */
async function apart(page: Page, window: Window): Promise<string[]> {
  const drawn = await page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("[data-stack]")].map(
      (stack) => ({
        id: stack.dataset.stack!,
        shown: stack.getAttribute("aria-hidden") !== "true",
        columns: [
          ...stack.querySelectorAll<HTMLElement>(
            "[data-strip] > [data-column]"
          ),
        ].map((column) => {
          const strip = column.parentElement!
          const style = getComputedStyle(strip)
          const gap = parseFloat(style.columnGap) || 0
          const room =
            strip.clientWidth -
            parseFloat(style.paddingLeft) -
            parseFloat(style.paddingRight) +
            gap
          return {
            id: column.dataset.column!,
            panes: [
              ...column.querySelectorAll<HTMLElement>(":scope > [data-tile]"),
            ].map((tile) => tile.dataset.tile!),
            share: Math.round(((column.offsetWidth + gap) / room) * 100),
          }
        }),
      })
    )
  )
  const kept = arrangedOf(window)
  const found: string[] = []
  const ids = (list: { id: string }[]) => list.map((one) => one.id).join(" ")
  if (ids(drawn) !== ids(kept)) found.push(`workspaces ${ids(drawn)}`)
  for (const [w, workspace] of kept.entries()) {
    const columns = drawn[w]?.columns ?? []
    if (ids(columns) !== ids(workspace.columns))
      found.push(`workspace ${w + 1}: columns ${ids(columns)}`)
    for (const [c, column] of workspace.columns.entries()) {
      const there = columns[c]
      if (!there || there.id !== column.id) continue
      if (there.panes.join(" ") !== ids(column.panes))
        found.push(`column ${column.id}: Tiles ${there.panes.join(" ")}`)
      const share = column.full
        ? 100
        : column.width !== undefined
          ? hundredths(column.width)
          : undefined
      // Only the workspace on screen is laid out to be read.
      const shown = drawn[w]?.shown
      if (share !== undefined && shown && Math.abs(there.share - share) > 1)
        found.push(`column ${column.id}: ${there.share}, kept ${share}`)
    }
  }
  return found
}

/**
 * Why this machine runs slower than it can, where it says so: at low load
 * a laptop on battery or in power-saver runs its cores at about half
 * their speed, and each key's ms with them (#1045). On Linux, the
 * `low-power` platform profile (`quiet` where it has none, as
 * power-profiles-daemon picks), or the machine's battery discharging, or
 * where no battery says, a mains supply that is off; on a Mac, Low Power
 * Mode or the battery. None elsewhere, and none where nothing can be read.
 */
function slowed(): string | undefined {
  if (process.platform === "darwin") {
    const pmset = (...args: string[]) => {
      try {
        return execFileSync("pmset", args, { encoding: "utf8", timeout: 5000 })
      } catch {
        return ""
      }
    }
    // A Mac with High Power Mode says `powermode`, 1 for Low Power.
    if (/^\s*(?:low)?powermode\s+1\b/m.test(pmset("-g")))
      return "Low Power Mode"
    if (pmset("-g", "batt").includes("'Battery Power'")) return "on battery"
    return undefined
  }
  if (process.platform !== "linux") return undefined
  const text = (path: string) => fileText(path)?.trim()
  const profile = text("/sys/firmware/acpi/platform_profile")
  if (profile === "low-power" || profile === "quiet") return "power-saver"
  const supplies = "/sys/class/power_supply"
  let names: string[]
  try {
    names = readdirSync(supplies)
  } catch {
    return undefined
  }
  const of = (name: string, what: string) => text(join(supplies, name, what))
  // A USB-C charger shows as a USB supply, and the mains one may read off
  // while it charges: a battery's own word comes first. Not a mouse's or a
  // headset's, which says it powers a Device.
  const batteries = names
    .filter(
      (name) => of(name, "type") === "Battery" && of(name, "scope") !== "Device"
    )
    .flatMap((name) => of(name, "status") ?? [])
  if (batteries.length > 0)
    return batteries.includes("Discharging") ? "on battery" : undefined
  const mains = names.filter((name) => of(name, "type") === "Mains")
  return mains.some((name) => of(name, "online") === "0")
    ? "on battery"
    : undefined
}

/**
 * Why this machine draws the window without a GPU: on Linux, no
 * `/dev/dri`, as on devbox and GitHub's runners. Chromium draws in
 * software there, and a workspace key takes 30 to 35 ms at rest (#4220):
 * the machine's speed, not the window's.
 */
function software(): string | undefined {
  if (process.platform !== "linux" || existsSync("/dev/dri")) return undefined
  return "no GPU: drawn in software"
}

/** A page titled Page, served here; its address. */
async function pageSite(): Promise<string> {
  site = createServer((_, response) => {
    response.writeHead(200, { "content-type": "text/html" })
    response.end("<title>Page</title><h1>Page</h1>")
  })
  await new Promise<void>((done) => site!.listen(0, "127.0.0.1", done))
  return `http://127.0.0.1:${(site.address() as AddressInfo).port}/`
}

/** A Strip of three terminals and a browser Pane on a page of `address`,
 * as motion.spec.ts has; the last terminal has the focus. */
async function strip(page: Page, address: string) {
  await newTerminal(page)
  const open = async (kind: string) => {
    await openNew(page, kind)
  }
  const screens = page.getByRole("region", { name: "Terminal screen" })
  for (let i = 0; i < 2; i++) {
    await open("Terminal")
    await expect(screens).toHaveCount(i + 2)
  }
  await open("Browser")
  const bar = page.getByRole("textbox", { name: "Address" })
  await bar.fill(address)
  await bar.press("Enter")
  await expect(page.locator("[data-held-by]")).toHaveCount(1)
  await screens.nth(2).click()
  // Nothing has the keyboard but the window: no cursor blinks.
  await page.waitForTimeout(500)
}

/** The phase pressed with the Sidebar hidden, the last. */
const HIDDEN = "focus, the Sidebar hidden"

/** A phase's keys, pressed one at a time as a Person does: each lands on
 * a window at rest. */
const PHASES: Record<string, string[]> = {
  width: [
    "Control+Alt+ArrowLeft",
    "Control+Alt+ArrowRight",
    "Control+Alt+ArrowRight",
    "Control+Alt+ArrowLeft",
    "Control+Alt+ArrowLeft",
    "Control+Alt+ArrowRight",
  ],
  maximize: ["Alt+KeyF", "Alt+KeyF", "Alt+KeyF", "Alt+KeyF"],
  // Along the terminals, never to the browser's page, which takes the
  // keys from there.
  focus: [
    "Alt+ArrowLeft",
    "Alt+ArrowLeft",
    "Alt+ArrowRight",
    "Alt+ArrowRight",
    "Alt+ArrowLeft",
    "Alt+ArrowRight",
  ],
  workspace: ["Alt+PageDown", "Alt+PageUp", "Alt+PageDown", "Alt+PageUp"],
  move: [
    "Alt+Shift+ArrowLeft",
    "Alt+Shift+ArrowRight",
    "Alt+Shift+ArrowLeft",
    "Alt+Shift+ArrowRight",
  ],
  // A New Pane opened, then closed: open and close, each three times.
  "open and close": [
    "Alt+KeyN",
    "Alt+KeyW",
    "Alt+KeyN",
    "Alt+KeyW",
    "Alt+KeyN",
    "Alt+KeyW",
  ],
  // The focus again, the Sidebar hidden first, so the counts show as the
  // switcher: they read the Sidebar and what the Pane in focus shows from
  // Here, and a move between Panes that show no Thread draws them not.
  [HIDDEN]: [
    "Alt+ArrowLeft",
    "Alt+ArrowLeft",
    "Alt+ArrowRight",
    "Alt+ArrowRight",
    "Alt+ArrowLeft",
    "Alt+ArrowRight",
  ],
}

/** The ms a phase's middle key is drawn within on GitHub's runners, with
 * room over the most it took in 276 runs of `ci`, near and far: the focus
 * 14.5, a workspace 25, a Pane opened 32, the others 11 (#2640). */
const MIDDLE = {
  width: 16,
  maximize: 16,
  focus: 20,
  [HIDDEN]: 16,
  move: 16,
  workspace: 33,
  open: 50,
}

/** What a phase measured: each key, React's drawings and the steps. */
type Measured = {
  keys: Reading["keys"]
  renders: Reading["renders"]
  steps: number
}

/** The numbers each phase's keys came to, by phase, `open and close` split
 * by its keys. */
function numbersOf(measured: Record<string, Measured>) {
  const numbers: Record<string, unknown> = {}
  for (const [name, { keys, renders, steps }] of Object.entries(measured)) {
    const perStep = (count: number) => Math.round((count / steps) * 100) / 100
    const drawings = {
      tiles: perStep(renders.tiles),
      widgets: perStep(renders.widgets),
    }
    if (name === "open and close") {
      numbers.open = { keys: keysOf(keys.filter((k) => k.code === "KeyN")) }
      numbers.close = { keys: keysOf(keys.filter((k) => k.code === "KeyW")) }
    } else numbers[name] = { keys: keysOf(keys), renders: drawings }
  }
  return numbers
}

/** Keeps `numbers` in test-results/keys.json under `latency`, and the
 * whole as a table in keys.md. */
function report(latency: number, numbers: Record<string, unknown>) {
  const out = test.info().project.outputDir
  const json = join(out, "keys.json")
  const all: Record<string, Record<string, unknown>> = existsSync(json)
    ? JSON.parse(readFileSync(json, "utf8"))
    : {}
  all[String(latency)] = numbers
  writeFileSync(json, `${JSON.stringify(all, null, 2)}\n`)
  type Row = {
    keys: ReturnType<typeof keysOf>
    renders?: { tiles: number; widgets: number }
  }
  const lines = Object.entries(all).flatMap(([ms, phases]) =>
    Object.entries(phases as Record<string, Row>).map(
      ([phase, { keys, renders }]) =>
        `| ${ms} | ${phase} | ${keys?.count ?? "–"} | ${keys?.missed ?? "–"} | ${keys?.p50 ?? "–"} · ${keys?.p95 ?? "–"} | ${keys?.framesLate.p95 ?? "–"} | ${renders?.tiles ?? "–"} | ${renders?.widgets ?? "–"} |`
    )
  )
  const text = [
    "## Key to drawn",
    "",
    "From each key to the Tiling's commit of what it changed, in ms, and the frames that began meanwhile; React's drawings of the Tiles and widgets for each key.",
    "",
    "| Engine late ms | Phase | Keys | Missed | ms p50 · p95 | Frames late p95 | Tiles a key | Widgets a key |",
    "| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |",
    ...lines,
    "",
  ].join("\n")
  writeFileSync(join(out, "keys.md"), text)
  console.log(text)
}

for (const latency of [0, 150]) {
  test.describe(`with the engine ${latency} ms away`, () => {
    test("each tiling key is drawn, and what is drawn is the engine's", async () => {
      test.setTimeout(180_000)
      const address = await pageSite()
      window = await startWindow({
        old: true,
        files: FREE,
        latency,
        look: STILL_BAR,
      })
      const { page } = window
      await strip(page, address)
      await page.evaluate(install)

      const measured: Record<string, Measured> = {}
      for (const [name, keys] of Object.entries(PHASES)) {
        if (name === HIDDEN) {
          await page.keyboard.press("Alt+KeyA")
          await expect(
            page.getByRole("complementary", { name: "Sidebar" })
          ).toBeHidden()
          await expect(
            page.locator("[data-widget='sidebar.counts'] > *")
          ).toHaveCount(1)
          await page.waitForTimeout(700)
        }
        await page.evaluate(reset, false)
        for (const key of keys) {
          await page.keyboard.press(key)
          await page.waitForTimeout(700)
        }
        const counted = await page.evaluate(read)
        measured[name] = {
          keys: counted.keys,
          renders: counted.renders,
          steps: keys.length,
        }
        // No prediction is left behind.
        await expect
          .poll(() => apart(page, window), { message: `after ${name}` })
          .toEqual([])
      }
      const numbers = numbersOf(measured)
      report(latency, numbers)

      // Each key drew again the two Tiles the focus moved between and no
      // other, the one in focus as its workspace left or came back, none
      // for a width, and no widget (ADR 0088, decision 7): a reconcile
      // draws nothing again.
      const each = (phase: string) => measured[phase].renders
      const steps = (phase: string) => measured[phase].steps
      expect(each("focus").tiles, "focus: Tiles drawn").toBe(2 * steps("focus"))
      expect(each("focus").widgets, "focus: widgets drawn").toBe(0)
      expect(each(HIDDEN).tiles, `${HIDDEN}: Tiles drawn`).toBe(
        2 * steps(HIDDEN)
      )
      expect(each(HIDDEN).widgets, `${HIDDEN}: widgets drawn`).toBe(0)
      expect(each("width").tiles, "width: Tiles drawn").toBe(0)
      expect(each("maximize").tiles, "maximize: Tiles drawn").toBe(0)
      expect(each("workspace").tiles, "workspace: Tiles drawn").toBe(
        steps("workspace")
      )
      // Each key is drawn without waiting for the host, near or far
      // (decision 11): no frame begins between a key and its commit, a
      // count however busy the machine is. It bounds no ms: a slow commit
      // in the key's own task counts none.
      const tiling = ["width", "maximize", "focus", "workspace", "move"]
      const opening = measured["open and close"].keys
      const open = keysOf(opening.filter((k) => k.code === "KeyN"))!
      const close = keysOf(opening.filter((k) => k.code === "KeyW"))!
      const counted = [
        ...[...tiling, HIDDEN].map((phase) => ({
          phase,
          keys: keysOf(measured[phase].keys)!,
        })),
        { phase: "open", keys: open },
        { phase: "close", keys: close },
      ]
      for (const { phase, keys } of counted) {
        expect(keys.missed, `${phase}: keys not drawn`).toBe(0)
        expect(keys.framesLate.max, `${phase}: frames late`).toBe(0)
      }
      // And in ms: the tiling keys within 16, all of them together, so one
      // key the machine held up does not fail it, as a phase of four
      // would; a Pane opened within a mount's budget, 50. Only on a machine
      // busy with a quarter of its cores at most, and not slowed: a busier
      // one times itself, not the window (focus and workspace keys, which
      // T-pred left as they were, took 35 to 90 ms before it at load 18 of
      // 20), and so does a slowed one (workspace and move keys took 20 to
      // 30 on a laptop on battery in power-saver, #1045), and so does one with
      // no GPU (a workspace key took 30 to 35 on devbox, #4220). There the ms are
      // only told, as the plan's §8.11 has them, a soft gate. The frames
      // late above hold either way. A close is only told: its commit lets
      // a Tile go in the key's own task, and takes longer than 16 (#894).
      // GitHub's runners are neither at rest nor alike, and their slowest
      // keys say so, but each phase's middle key does not (#2640): that
      // one is held there, at any load, and the slowest only told.
      const all = keysOf(tiling.flatMap((phase) => measured[phase].keys))!
      const runner = process.env.CI
        ? `a runner at load ${loadACore().toFixed(2)} a core`
        : undefined
      const why = runner ?? busy() ?? slowed() ?? software()
      if (why)
        test.info().annotations.push({
          type: "slowest keys",
          description: `${why}, not gated: tiling keys p95 ${all.p95} ms, open p95 ${open.p95} ms`,
        })
      else {
        expect(all.p95, "tiling keys: key to drawn p95").toBeLessThanOrEqual(16)
        expect(open.p95, "open: key to drawn p95").toBeLessThanOrEqual(50)
      }
      if (runner)
        for (const [phase, ms] of Object.entries(MIDDLE))
          expect(
            counted.find((one) => one.phase === phase)!.keys.p50,
            `${phase}: key to drawn, the middle key`
          ).toBeLessThanOrEqual(ms)
      test.info().annotations.push({
        type: "close",
        description: `close p95 ${close.p95} ms, not gated in ms`,
      })
    })

    test("ten tiling keys pressed faster than the Window draws land in order, as the engine has them", async () => {
      window = await startWindow({ old: true, files: FREE, latency })
      const { page } = window
      const { composer: box } = await firstThread(page)
      await expect(box).toBeFocused()
      for (let n = 1; n <= 3; n++) await newTile(page)
      const [[thread], [one], [two], [three]] = await layoutOf(page)
      // roma-day.spec.ts's ten, in one task of the page.
      await pressAtOnce(page, TEN_KEYS)
      await expect
        .poll(() => layoutOf(page))
        .toEqual([[three], [one], [two], [thread]])
      await expect(page.locator(`[data-tile="${three}"]`)).toHaveAttribute(
        "data-focused",
        "true"
      )
      await expect.poll(() => apart(page, window)).toEqual([])
    })
  })
}

/**
 * What the page says to the engine from now, counted by method; and its
 * socket to the engine, for a test that breaks the connection. A test
 * that `swallow`s a method sends its next call with `params` instead, as
 * one the engine refuses.
 */
async function hearSent(page: Page) {
  await page.evaluate(() => {
    const kept = window as unknown as Sent
    kept.sent = {}
    kept.widths = new Map()
    const send = WebSocket.prototype.send
    WebSocket.prototype.send = function (data) {
      if (typeof data !== "string") return send.call(this, data)
      const frame = JSON.parse(data) as {
        method?: string
        command?: string
        params?: { width?: string }
      }
      // A call on a closing socket goes nowhere. The engine can hear a
      // command again after a reconnect, under the same ID.
      if (
        this.readyState === WebSocket.OPEN &&
        frame.method === "workspaces.size" &&
        frame.command &&
        frame.params?.width
      ) {
        kept.socket = this
        kept.widths.set(frame.command, frame.params.width)
      }
      if (!frame.method) return send.call(this, data)
      kept.sent[frame.method] = (kept.sent[frame.method] ?? 0) + 1
      const instead = kept.swallow?.[frame.method]
      if (!instead) return send.call(this, data)
      delete kept.swallow![frame.method]
      return send.call(this, JSON.stringify({ ...frame, params: instead }))
    }
  })
  return () => page.evaluate(() => (window as unknown as Sent).sent)
}

type Sent = {
  sent: Record<string, number>
  widths: Map<string, string>
  back?: number
  first?: { width: number; focus?: string }
  socket?: WebSocket
  swallow?: Record<string, object>
}

/** Every step, in order, even where an earlier step had the final width too. */
const widthsSent = (page: Page) =>
  page.evaluate(() => [...(window as unknown as Sent).widths.values()])

/** The page's warnings, as they come. */
function warningsOf(page: Page): string[] {
  const warnings: string[] = []
  page.on("console", (message) => {
    if (message.type() === "warning") warnings.push(message.text())
  })
  return warnings
}

/** What the card actually draws as the Agent's share of its width. */
const shareOf = (card: Locator) =>
  card.evaluate((element) =>
    Math.round(
      (100 * parseFloat(getComputedStyle(element).gridTemplateColumns)) /
        element.clientWidth
    )
  )

/** The column of a Pane as the engine keeps it. */
function columnOf(id: string | null) {
  return arrangedOf(window)
    .flatMap((w) => w.columns)
    .find((c) => c.panes.some((p) => p.id === id))!
}

/** The Agent and Files, half the card each, the focus in Files. */
async function besideFiles(latency: number) {
  window = await startWindow({ latency })
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files", exact: true }).click()
  const tiles = card.locator("section[data-tile]")
  const agent = card.getByRole("region", { name: "hello", exact: true })
  await expect(tiles.locator("visible=true")).toHaveCount(2)
  const id = await agent.getAttribute("data-tile")
  const thread = () => columnOf(id)
  await window.asWindow("workspaces.size", {
    column: thread().id,
    width: "1/2",
  })
  await expect.poll(() => shareOf(card)).toBe(50)
  await expect(agent).toHaveAttribute("data-focused", "false")
  const drawn = await tiles.elementHandles()
  const stillThere = async () => {
    for (const tile of drawn)
      expect(await tile.evaluate((tile) => tile.isConnected)).toBe(true)
  }
  return { page, card, agent, thread, stillThere }
}

test.describe("a key drawn before the engine answers", () => {
  test("a Pane drawn before the engine has it stays the one drawn: its terminal keeps its stream, its page its document", async () => {
    test.setTimeout(120_000)
    // Long enough to open a tab and type before the engine answers.
    const late = 1500
    const address = await pageSite()
    window = await startWindow({ latency: late })
    const { app, page, dir } = window
    const warnings = warningsOf(page)
    const { card } = await cardTask(window)
    const sent = await hearSent(page)
    const tiles = card.locator("section[data-tile]")
    const kept = () =>
      arrangedOf(window).flatMap((w) =>
        w.columns.flatMap((c) => c.panes.map((p) => p.id))
      )
    const before = await tiles.count()

    // A terminal, drawn at once: its Tile is taken as drawn, before the
    // engine's word can come.
    const pressed = Date.now()
    await page.keyboard.press("Control+Alt+Enter")
    await expect(tiles).toHaveCount(before + 1)
    const tile = card.locator('section[data-tile][data-focused="true"]')
    const id = (await tile.getAttribute("data-tile"))!
    const drawn = await tile.elementHandle()
    expect(Date.now() - pressed, "taken before the engine spoke").toBeLessThan(
      late - 100
    )
    // The engine's fact draws it by the same ID, in the same Tile.
    await expect.poll(kept).toContain(id)
    const screen = page
      .locator(`[data-tile="${id}"]`)
      .getByRole("region", { name: "Terminal screen" })
    await expect(screen).toHaveAttribute("data-state", "running")
    expect(await drawn!.evaluate((tile) => tile.isConnected)).toBe(true)
    // Its program hears what is typed, on the one stream it started.
    const typed = join(dir, "typed-once")
    await screen.click()
    await page.keyboard.type(`: > '${typed}'`)
    await page.keyboard.press("Enter")
    await expect.poll(() => existsSync(typed)).toBe(true)
    expect(await sent()).toMatchObject({
      "terminal.open": 1,
      "terminal.watch": 1,
    })

    // A page, opened from the card and given its address before the
    // engine's word comes: one page, loaded once.
    await app.evaluate(({ app }) => {
      const pages = { made: 0, loaded: [] as string[] }
      Object.assign(globalThis, { pages })
      app.on("web-contents-created", (_, contents) => {
        if (contents.getType() !== "webview") return
        pages.made++
        contents.on("did-finish-load", () =>
          pages.loaded.push(contents.getURL())
        )
      })
    })
    await card.getByRole("button", { name: "Open beside the Agent" }).click()
    const opened = Date.now()
    await page.getByRole("menuitem", { name: "Browser", exact: true }).click()
    const bar = page.getByRole("textbox", { name: "Address" })
    await bar.fill(address)
    await bar.press("Enter")
    await expect(page.locator("[data-held-by]")).toHaveCount(1)
    expect(
      Date.now() - opened,
      "its page made before the engine spoke"
    ).toBeLessThan(late - 100)
    const browser = (await tile.getAttribute("data-tile"))!
    expect(browser).not.toBe(id)
    await expect.poll(kept).toContain(browser)
    await expect
      .poll(() =>
        app.evaluate(({ webContents }) =>
          webContents
            .getAllWebContents()
            .filter((c) => c.getType() === "webview")
            .map((c) => c.getTitle())
        )
      )
      .toEqual(["Page"])
    // Long enough for a second document to have come, were there one.
    await page.waitForTimeout(late)
    expect(
      await app.evaluate(() => (globalThis as { pages?: object }).pages)
    ).toEqual({ made: 1, loaded: [address] })
    const slot = card.locator(`[data-tile="${browser}"] [data-holds]`)
    const holder = await slot.getAttribute("data-holds")
    await expect(slot).toBeInViewport()
    await expect(page.locator(`[data-held-by="${holder}"]`)).toBeInViewport()
    expect(warnings.filter((text) => text.includes("another ID"))).toEqual([])
  })

  test("a width the engine refuses is drawn at once, then put back without undoing the next key", async () => {
    const late = 500
    const { page, card, agent, thread, stillThere } = await besideFiles(late)
    const warnings = warningsOf(page)
    await hearSent(page)
    // Send a column the engine does not have. Read the very first frame
    // after the keys, even if the test runner itself is slow.
    await card.evaluate((element) => {
      const kept = window as unknown as Sent
      kept.swallow = {
        "workspaces.size": {
          column: "00000000-0000-4000-8000-0000000000ff",
          width: "2/3",
        },
      }
      const readFrame = () => {
        const width = Math.round(
          (100 * parseFloat(getComputedStyle(element).gridTemplateColumns)) /
            element.clientWidth
        )
        kept.first ??= {
          width,
          focus: element.querySelector<HTMLElement>(
            '[data-tile][data-focused="true"]'
          )?.dataset.tile,
        }
        if (width === 67) requestAnimationFrame(readFrame)
        else kept.back = performance.now()
      }
      globalThis.addEventListener(
        "keydown",
        () => requestAnimationFrame(readFrame),
        { capture: true, once: true }
      )
    })
    const { before } = await pressAtOnce(page, ["Alt+KeyR", "Alt+ArrowLeft"])
    const focus = await agent.getAttribute("data-tile")
    await expect
      .poll(() => page.evaluate(() => (window as unknown as Sent).first))
      .toEqual({ width: 67, focus })
    await expect
      .poll(() =>
        warnings.filter((text) =>
          text.startsWith("The workspaces did not change")
        )
      )
      .toHaveLength(1)
    await expect.poll(() => shareOf(card)).toBe(50)
    await expect
      .poll(() => page.evaluate(() => (window as unknown as Sent).back))
      .toBeGreaterThanOrEqual(before + late)
    await expect(agent).toHaveAttribute("data-focused", "true")
    expect(thread().width).toBe("1/2")
    await stillThere()
  })

  test("a change from elsewhere while keys wait for their answers stays under them", async () => {
    const { page, card, thread, stillThere } = await besideFiles(500)
    await hearSent(page)
    const files = await card
      .locator('[data-tile][data-focused="true"]')
      .getAttribute("data-tile")
    const column = columnOf(files).id
    const project = projectId(window, "Work")
    await page.keyboard.press("Alt+KeyR")
    // This tab has to come from the engine, under the steps the card
    // drew without waiting for it.
    await window.asWindow("workspaces.open", {
      project,
      kind: "git.diff",
      args: { scope: { kind: "changes" } },
      place: { to: "stack", column, index: 1 },
    })
    await pressAtOnce(page, ["Alt+KeyR", "Alt+KeyR", "Alt+Shift+KeyR"])
    await expect
      .poll(() => widthsSent(page))
      .toEqual(["2/3", "1/3", "1/2", "1/3"])
    await expect.poll(() => thread().width).toBe("1/3")
    await expect.poll(() => shareOf(card)).toBe(33)
    await expect(card.getByRole("tab")).toHaveCount(2)
    expect(columnOf(files).panes).toHaveLength(2)
    expect(await shareOf(card)).toBe(33)
    await stillThere()
  })

  test("keys pressed as the connection breaks land in order, drawn as the engine then has them", async () => {
    test.setTimeout(120_000)
    const late = 1500
    const { page, card, agent, thread, stillThere } = await besideFiles(late)
    await hearSent(page)
    // The last width, 1/3, came in neither the initial arrangement nor
    // either call made before disconnecting.
    const { before } = await pressAtOnce(page, ["Alt+KeyR", "Alt+Shift+KeyR"])
    await page.evaluate(() => (window as unknown as Sent).socket!.close())
    await pressAtOnce(page, ["Alt+KeyR", "Alt+KeyR", "Alt+ArrowLeft"])
    await expect.poll(() => shareOf(card)).toBe(33)
    await expect(agent).toHaveAttribute("data-focused", "true")
    expect(
      (await page.evaluate(() => performance.now())) - before,
      "drawn before the engine spoke"
    ).toBeLessThan(late)
    await expect
      .poll(() => widthsSent(page))
      .toEqual(["2/3", "1/2", "2/3", "1/3"])
    await expect.poll(() => thread().width).toBe("1/3")
    await expect.poll(() => shareOf(card)).toBe(33)
    await expect(agent).toHaveAttribute("data-focused", "true")
    await stillThere()
    await page.reload()
    await expect.poll(() => shareOf(card)).toBe(33)
  })
})
