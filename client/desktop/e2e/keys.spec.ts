/**
 * How soon a tiling key is drawn (ADR 0088, decision 11; the plan's
 * §8.11). A Task with Files beside it, another with three terminals
 * and a browser. Once with the engine near and once with every word
 * it says 150 ms late, as a host far away.
 *
 * For each key the probe takes the time from the key to the Tiling's
 * commit of what it changed, and the frames that began meanwhile
 * (motion-probe.ts): a key committed before the next frame begins is
 * drawn in it. It counts React's drawings of the Tiles and the widgets
 * for each key too, as motion.spec.ts does, so a reconcile that draws
 * again shows; and the card's and the sidebar's, and what read layout
 * before the commit (`COUNTED`). Once each phase is over, the card draws the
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
import { round } from "./motion-trace"
import {
  busy,
  openBeside,
  call,
  cardTask,
  hold,
  threadNamed,
  loadACore,
  pressAtOnce,
  projectId,
  read as fileText,
  startWindow,
  type Window,
} from "./window"
import { slowerThanUsual, yardstick } from "./yardstick"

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

/** All the Panes, even a hidden Task's, in the engine's order, and the
 * visible Agent's share of the card. No prediction left behind. */
async function apart(card: Locator, agent: Locator): Promise<string[]> {
  const tiles = await card
    .locator("section[data-tile]")
    .evaluateAll((nodes) => nodes.map((node) => node.getAttribute("data-tile")))
  const kept = arrangedOf(window).flatMap((one) => one.columns)
  const panes = kept.flatMap((column) => column.panes.map((pane) => pane.id))
  const found: string[] = []
  if (tiles.join(" ") !== panes.join(" "))
    found.push("Tiles " + tiles.join(" ") + ", kept " + panes.join(" "))
  const id = await agent.getAttribute("data-tile")
  const width = kept.find((c) => c.panes.some((p) => p.id === id))?.width
  const share = await shareOf(card)
  if (!width || Math.abs(share - hundredths(width)) > 1)
    found.push("Agent " + share + ", kept " + width)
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

/** Leave a busy arrangement behind the Task whose keys are measured. */
async function behind(window: Window) {
  const { page } = window
  const { card } = await cardTask(window, "earlier")
  for (let i = 1; i <= 3; i++) {
    await openBeside(page, "Terminal")
    await expect(
      card.getByRole("region", { name: "Terminal screen", includeHidden: true })
    ).toHaveCount(i)
  }
  await openBeside(page, "Browser")
  const bar = page.getByRole("textbox", { name: "Address" })
  await bar.fill(await pageSite())
  await bar.press("Enter")
  await expect(page.locator("[data-held-by]")).toHaveCount(1)
  await card.getByText("You said: earlier").click()
}

/** The phase pressed with the Sidebar hidden, the last. */
const HIDDEN = "focus, the Sidebar hidden"

/** A phase's keys, pressed one at a time as a Person does: each lands on
 * a window at rest. */
const focus = Array<string>(3)
  .fill("Alt+ArrowLeft")
  .flatMap((left) => [left, "Alt+ArrowRight"])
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
  focus,
  task: ["Alt+Minus", "Alt+Minus", "Alt+Minus", "Alt+Minus"],
  cycle: ["Alt+KeyR", "Alt+Shift+KeyR", "Alt+Shift+KeyR", "Alt+KeyR"],
  // Close the Files tab, then open it again.
  "open and close": [
    "Alt+KeyW",
    "Alt+KeyE",
    "Alt+KeyW",
    "Alt+KeyE",
    "Alt+KeyW",
    "Alt+KeyE",
  ],
  [HIDDEN]: focus,
}

/** Keep the same ceilings as the Strip (#2640) for a step, a change
 * of Task and opening a Pane, respectively. They are for GitHub's usual
 * runner: one was so slow that a change of Task took 33 to 41, not 24, so
 * each grows by as much as the yardstick does (yardstick.ts, #5849), never
 * past `TOO_SLOW` times. */
const MIDDLE = {
  width: 16,
  maximize: 16,
  focus: 20,
  [HIDDEN]: 16,
  cycle: 16,
  task: 33,
  open: 50,
}

/** A runner this many times slower than the usual one can't judge a key
 * over its ceiling: the test fails and says so. */
const TOO_SLOW = 2

/** The two Tiles the focus moves between, and the card that says so. */
const FOCUS = { tiles: 2, card: 1, reads: [] }

/**
 * What each key of a phase draws, and why that much: a count is the same
 * on every runner, where a time is not (#5777). No tiling key draws the
 * sidebar whole, or a widget (ADR 0088, decision 7). The Tiles' counts are
 * motion-budget.json's too, for motion.spec.ts's own arrangement.
 */
const COUNTED: Record<
  string,
  { tiles: number; card: number; reads: string[] }
> = {
  // The width is the card's grid. The step is from the width on screen,
  // which a hand may have left between two (`cardRoom`), and nothing was
  // written before it is read.
  width: { tiles: 0, card: 1, reads: ["clientWidth of div"] },
  cycle: { tiles: 0, card: 1, reads: ["clientWidth of div"] },
  // A second drawing of the card takes the whole Thread with it, and that
  // and an early layout each took as long as the key had (#5785).
  maximize: { tiles: 0, card: 1, reads: [] },
  focus: FOCUS,
  [HIDDEN]: FOCUS,
  // The two Agents' Tiles. The card has the details' switch of each Thread
  // it showed before, so it is not drawn again as the Thread says it (#5812).
  task: { tiles: 2, card: 1, reads: [] },
  // The Pane closed goes, and the Agent's Tile has the focus. No other
  // Pane's is drawn, in this Task or another (#5798).
  close: { tiles: 1, card: 1, reads: [] },
  // The Agent's Tile, and the new one twice: Files starts with no folder
  // and keeps the one it listed (`useTop`), which its tab names, so the
  // card is drawn again too.
  open: { tiles: 3, card: 2, reads: [] },
}

/**
 * Each key against the other keys of its run (`shareOfRun`), the middle of
 * 24 tables of CI, 2026-12-30 (#5777), and how much one may grow. A runner
 * twice as slow is so for each key, and a share stays: `maximize` was 0.34
 * to 0.51 in them, and 0.75 to 0.83 while it was twice as slow (#5785),
 * which no ceiling in ms saw. It holds what no count sees, the same drawing
 * grown dearer; what makes every key slower is `MIDDLE`'s. A key made
 * faster raises the others' shares: a PR that changes these numbers shows
 * the old table and the new. `width` and `cycle` take 2 to 4 ms, and their
 * shares jump: their counts hold them.
 */
const SHARE = { maximize: 0.44, focus: 0.71, task: 1.7, open: 1.27 }
const GROWTH = 1.5

/** The keys a share is taken against: the slow ones, whose time jumps
 * least. */
const AGAINST = ["focus", "task", "open", "close", HIDDEN]

/** A phase's middle key over the geometric mean of the others' of
 * `AGAINST`; none where one of them was not drawn. */
function shareOfRun(phase: string, numbers: Record<string, Row>) {
  const others = AGAINST.filter((other) => other !== phase)
  const product = others.reduce(
    (ms, other) => ms * (numbers[other].keys?.p50 ?? 0),
    1
  )
  const own = numbers[phase].keys?.p50
  return own && product
    ? round(own / product ** (1 / others.length), 2)
    : undefined
}

/** A phase's numbers, as keys.json has them. */
type Row = {
  keys: ReturnType<typeof keysOf>
  renders: { tiles: number; card: number; widgets: number }
  share?: number
}

/** What keys.json has for each latency: how many times slower than usual
 * the machine was, and its phases. */
type Run = { slower: number; phases: Record<string, Row> }

/** What a phase measured: what each of its keys was, and drew. */
type Measured = {
  key: Reading["keys"][number]
  renders: Reading["renders"]
}[]

/** What a key's numbers stand under: its phase, or for the one that opens
 * and closes a Pane in turn, which of the two it does. */
const phaseOf = (name: string, key: string) =>
  name !== "open and close" ? name : key === "Alt+KeyE" ? "open" : "close"

/** A phase's keys as the probe read them. */
const pressed = (measured: Measured) => measured.map((one) => one.key)

/** The numbers each phase's keys came to, each with its share of the run. */
function numbersOf(measured: Record<string, Measured>) {
  const numbers: Record<string, Row> = {}
  for (const [phase, each] of Object.entries(measured)) {
    const perKey = (what: keyof Row["renders"]) =>
      round(
        each.reduce((sum, { renders }) => sum + renders[what], 0) / each.length,
        2
      )
    numbers[phase] = {
      keys: keysOf(pressed(each)),
      renders: {
        tiles: perKey("tiles"),
        card: perKey("card"),
        widgets: perKey("widgets"),
      },
    }
  }
  for (const phase of Object.keys(numbers))
    numbers[phase].share = shareOfRun(phase, numbers)
  return numbers
}

/** Keeps `run` in test-results/keys.json under `latency`, and the whole
 * as a table in keys.md. */
function report(latency: number, run: Run) {
  const out = test.info().project.outputDir
  const json = join(out, "keys.json")
  const all: Record<string, Run> = existsSync(json)
    ? JSON.parse(readFileSync(json, "utf8"))
    : {}
  all[String(latency)] = run
  writeFileSync(json, `${JSON.stringify(all, null, 2)}\n`)
  const lines = Object.entries(all).flatMap(([ms, { slower, phases }]) =>
    Object.entries(phases).map(
      ([phase, { keys, renders, share }]) =>
        `| ${ms} | ${phase} | ${keys?.count ?? "–"} | ${keys?.missed ?? "–"} | ${keys?.p50 ?? "–"} · ${keys?.p95 ?? "–"} | ${keys?.framesLate.p95 ?? "–"} | ${renders.tiles} | ${renders.widgets} | ${renders.card} | ${share ?? "–"} | ${slower} |`
    )
  )
  const text = [
    "## Key to drawn",
    "",
    "From each key to the Tiling's commit of what it changed, in ms, and the frames that began meanwhile; React's drawings of the Tiles, the widgets and the card for each key; and the middle key's share, its ms over the other keys', which a slow runner does not move. Machine is how many times slower than GitHub's usual runner this one was, by work with none of Banda's code in it.",
    "",
    "| Engine late ms | Phase | Keys | Missed | ms p50 · p95 | Frames late p95 | Tiles a key | Widgets a key | Card a key | Share | Machine |",
    "| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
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
      window = await startWindow({ latency, look: STILL_BAR })
      await behind(window)
      const { page, card, agent } = await filesInFront(window)
      // Neither Task has news. With the sidebar hidden the widget
      // shows its calm Mark even when focus moves to the Agent.
      for (const title of ["earlier", "hello"])
        call(window, "agents.read", { thread: threadNamed(window, title)!.id })
      await page.waitForTimeout(700)
      await page.evaluate(install)

      const before = await yardstick(page)
      const measured: Record<string, Measured> = {}
      for (const [name, keys] of Object.entries(PHASES)) {
        if (name === HIDDEN) {
          await page.keyboard.press("Alt+KeyA")
          await expect(
            page.getByRole("complementary", { name: "Sidebar" })
          ).toBeHidden()
          await expect(
            page.locator("[data-widget='sidebar.counts']").getByRole("img", {
              name: "Nothing waits for you, nothing works",
            })
          ).toBeVisible()
          await page.waitForTimeout(700)
        }
        const files = card.getByRole("tab", { name: "Work", exact: true })
        if (name === "task") {
          await agent.getByText("You said: hello").click()
          await expect(agent).toHaveAttribute("data-focused", "true")
          await page.waitForTimeout(700)
        }
        if (name === "open and close" || name === HIDDEN) {
          await files.click()
          await expect(agent).toHaveAttribute("data-focused", "false")
          await page.waitForTimeout(700)
        }
        for (const [step, key] of keys.entries()) {
          await page.evaluate(reset, false)
          await page.keyboard.press(key)
          if (key === "Alt+Minus") {
            const to = step % 2 === 0 ? "earlier" : "hello"
            await expect(
              card.getByRole("region", { name: to, exact: true })
            ).toHaveAttribute("data-focused", "true")
          }
          if (key === "Alt+KeyW") await expect(files).toHaveCount(0)
          // Named so only once Files kept its folder: its last drawing.
          if (key === "Alt+KeyE")
            await expect(files).toHaveAttribute("aria-selected", "true")
          await page.waitForTimeout(700)
          // Check every step: a mutation elsewhere in the card could
          // count as a draw even if the action had done nothing.
          if (name === "width" || name === "cycle") {
            const shares =
              name === "width" ? [33, 50, 67, 50, 33, 50] : [67, 50, 33, 50]
            await expect.poll(() => shareOf(card)).toBe(shares[step])
          }
          if (name === "maximize")
            await expect(agent).toBeVisible({ visible: step % 2 === 1 })
          if (name === "focus" || name === HIDDEN)
            await expect(agent).toHaveAttribute(
              "data-focused",
              String(step % 2 === 0)
            )
          const { keys: own, renders } = await page.evaluate(read)
          expect(
            own.map((one) => one.code),
            `${name}, key ${step + 1}`
          ).toEqual([key.split("+").at(-1)])
          ;(measured[phaseOf(name, key)] ??= []).push({ key: own[0], renders })
        }
        // No prediction is left behind.
        await expect
          .poll(() => apart(card, agent), { message: `after ${name}` })
          .toEqual([])
      }
      const numbers = numbersOf(measured)
      const slower = slowerThanUsual(before, await yardstick(page))
      report(latency, { slower, phases: numbers })

      // Each key draws what it changes and no more, and works out no layout
      // in its own task but what it needs (`COUNTED`).
      for (const [phase, each] of Object.entries(measured)) {
        const { tiles, card, reads } = COUNTED[phase]
        for (const { key, renders } of each) {
          const drawn = { ...renders, reads: key.reads }
          expect(drawn, `${phase}: what a key drew and read`).toEqual({
            tiles,
            card,
            widgets: 0,
            sidebar: 0,
            reads,
          })
        }
      }
      // Each key is drawn without waiting for the host, near or far
      // (decision 11): no frame begins between a key and its commit, a
      // count however busy the machine is. It bounds no ms: a slow commit
      // in the key's own task counts none.
      const tiling = ["width", "maximize", "focus", "task", "cycle"]
      const open = numbers.open.keys!
      const close = numbers.close.keys!
      for (const [phase, { keys }] of Object.entries(numbers)) {
        expect(keys!.missed, `${phase}: keys not drawn`).toBe(0)
        expect(keys!.framesLate.max, `${phase}: frames late`).toBe(0)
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
      const all = keysOf(tiling.flatMap((phase) => pressed(measured[phase])))!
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
      if (runner) {
        for (const [phase, ms] of Object.entries(MIDDLE)) {
          const middle = numbers[phase].keys!.p50!
          // Within the ceiling as it stands, a slow runner has judged it too.
          if (middle > ms)
            expect(
              slower,
              `${phase} took ${middle} ms of ${ms}, and the runner is too slow to judge it: times slower than usual`
            ).toBeLessThanOrEqual(TOO_SLOW)
          expect(
            middle,
            `${phase}: key to drawn, the middle key, on a machine ${slower} times slower than usual`
          ).toBeLessThanOrEqual(ms * Math.max(1, slower))
        }
        for (const [phase, share] of Object.entries(SHARE))
          expect(
            numbers[phase].share,
            `${phase}: the middle key against the other keys of this run`
          ).toBeLessThanOrEqual(share * GROWTH)
      }
      test.info().annotations.push({
        type: "close",
        description: `close p95 ${close.p95} ms, not gated in ms`,
      })
    })

    test("ten tiling keys pressed faster than the Window draws land in order, as the engine has them", async () => {
      const { page, card, agent, thread } = await besideFiles(latency)
      await hearSent(page)
      // No frame and no word from the engine between any of the ten.
      await pressAtOnce(page, [
        "Alt+KeyR",
        "Alt+KeyR",
        "Alt+Shift+KeyR",
        "Alt+KeyR",
        "Alt+ArrowLeft",
        "Alt+KeyR",
        "Alt+Shift+KeyR",
        "Alt+KeyR",
        "Alt+KeyR",
        "Alt+KeyR",
      ])
      await expect
        .poll(() => widthsSent(page))
        .toEqual([
          "2/3",
          "1/3",
          "2/3",
          "1/3",
          "1/2",
          "1/3",
          "1/2",
          "2/3",
          "1/3",
        ])
      await expect(agent).toHaveAttribute("data-focused", "true")
      await expect.poll(() => thread().width).toBe("1/3")
      await expect.poll(() => shareOf(card)).toBe(33)
      await expect.poll(() => apart(card, agent)).toEqual([])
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
  return filesInFront(window)
}

async function filesInFront(window: Window) {
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  await openBeside(page, "Files")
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
    // Hold the call itself. The test runner can be slower than the
    // simulated round trip even though the window drew the first frame.
    const giveTerminal = await hold(page, "workspaces.open", { ordered: true })
    await page.keyboard.press("Control+Alt+Enter")
    await expect(tiles).toHaveCount(before + 1)
    const tile = card.locator('section[data-tile][data-focused="true"]')
    const id = (await tile.getAttribute("data-tile"))!
    const drawn = await tile.elementHandle()
    expect(kept()).not.toContain(id)
    expect(await giveTerminal()).toBe(1)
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
    const givePage = await hold(page, "workspaces.open", { ordered: true })
    await page.getByRole("menuitem", { name: "Browser", exact: true }).click()
    const bar = page.getByRole("textbox", { name: "Address" })
    await bar.fill(address)
    await bar.press("Enter")
    await expect(page.locator("[data-held-by]")).toHaveCount(1)
    const browser = (await tile.getAttribute("data-tile"))!
    expect(browser).not.toBe(id)
    expect(kept()).not.toContain(browser)
    expect(await givePage()).toBe(1)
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
    await expect(card.locator("[data-carries]").getByRole("tab")).toHaveCount(2)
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
