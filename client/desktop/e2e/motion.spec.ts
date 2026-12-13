/**
 * How the Tiling moves, measured on the real app (ADR 0088, decision 13):
 * a Strip of three terminals and a browser Pane, the first terminal
 * printing off screen and, for a while, the last on screen, as Agents'
 * do; then the window left quiet, nothing holding the keyboard, a
 * column's width stepped, the focus stepped along the Strip, a column
 * maximized, the workspaces stepped, and the overview opened and closed;
 * then the sidebar list as an Agent's day moves it, and the window once
 * its batch is over. The browser's page shows in every phase but the
 * last two: the Marks, which only live, as their Threads take the Tiling
 * over (ADR 0099, decision 4), and ten Agents at work, each Mark showing
 * what its Agent does (ADR 0099, step 3). Their loops step 12 times a
 * second (ADR 0117): it fails where the window shows more than 20 frames
 * a second for them, or where one in view is not held and stepped.
 *
 * It is four tests, each in a window of its own started as the others
 * are, so CI's shards share them out (#3155): the printing and the quiet
 * window, the moves, the sidebar and the window settled, and the Marks
 * with the Agents at work.
 *
 * For each phase it reports the main thread's work a second, from Chrome's
 * own counters; what motion-probe.ts counts in the page (ticks, layout read
 * inside them, each terminal's draws and fits, long tasks and frames, slow
 * keys, how far the page trails its slot, React's drawings of the Tiles,
 * Strips, widgets and sidebar, for each key a phase presses too); and,
 * from a trace of the phase
 * (motion-trace.ts), the frames presented and dropped and the main
 * thread's work in each moving frame. It fails where a measure has nothing
 * to stand on, so a broken probe never reads as a perfect 0. A phase the
 * logo's trick landed in is measured again: a still one up to three times
 * in all, one that moves once more, after the trick (#738).
 *
 * The numbers go to test-results/motion.json and, for a Person to read,
 * test-results/motion.md. The playwright config runs it again on a screen of
 * 1.6 pixels to the point. motion-budget.json holds the budgets and the
 * numbers recorded on main; while it is in record mode, a phase that does
 * worse only warns (motion-report.ts).
 *
 * - `MOTION_RECORD=1` writes this run's numbers into motion-budget.json:
 *   with `--repeat-each=3`, the median of three. Each test writes its own
 *   phases, so a recording runs all four on one machine, not in shards.
 * - `MOTION_TRACE=off` takes no trace; `MOTION_TRACE=keep` keeps them in
 *   the test's output folder.
 * - `MOTION_PROFILE=width,overview` writes those phases' CPU profiles to
 *   the test's output folder.
 */
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import type { Shown } from "@banda/ui/lib/mark-state"
import { expect, test } from "@playwright/test"
import { install, read, reset, STILL_BAR } from "./motion-probe"
import { perSecondOf, report, type Phase } from "./motion-report"
import { STEPS_AT_LEAST, STEPS_AT_MOST, steppedOf } from "./loops"
import {
  animationsOf,
  MARKS,
  startTrace,
  stopTrace,
  summarise,
  within,
} from "./motion-trace"
import {
  call,
  finish,
  FREE,
  leaveSidebar,
  loadACore,
  newTerminal,
  openNew,
  pressInPage,
  send,
  sidebarOf,
  startAgent,
  startWindow,
  textOf,
  threadNamed,
  toastsOf,
  type Window,
} from "./window"

let window: Window
/** The window the test running started, until it closes. */
let current: Window | undefined

/** What the engine keeps of what each Pane said it shows. */
function named(): unknown[] {
  type Kept = { columns: { panes: { named?: unknown }[] }[] }
  const listed = JSON.parse(window.banda("call", "workspaces.list")) as {
    ok: { workspaces: Kept[] }
  }
  return listed.ok.workspaces.flatMap((w) =>
    w.columns.flatMap((c) => c.panes.map((pane) => pane.named ?? null))
  )
}

let site: Server | undefined

test.afterEach(async () => {
  // A turn still at work holds the window's close some five minutes
  // (#3173): each is stopped first, and the window closes even when an
  // engine gone wrong refuses that.
  try {
    if (current) {
      const { tasks } = call(current, "agents.tasks") as {
        tasks: { latest?: { turn: string; state: string } }[]
      }
      for (const { latest } of tasks)
        if (latest?.state === "running")
          call(current, "agents.stop", { turn: latest.turn })
    }
  } finally {
    await current?.close()
    current = undefined
    site?.close()
  }
})

/** How long use-live.ts holds what the engine says of a Thread whose Tile
 * is hidden before it draws it (`HELD.hidden`). */
const HELD_HIDDEN_MS = 5000

const tracing = process.env.MOTION_TRACE ?? "on"
const traced = tracing !== "off"
const keep = tracing === "keep"
const profiled = process.env.MOTION_PROFILE?.split(",") ?? []

/** A window as each test here starts it: a Strip of three terminals and a
 * browser Pane, both terminals printing, the probe in its page, and how
 * a phase is measured into `phases`. */
async function start() {
  const scale = Number(test.info().project.metadata.scale ?? 1)
  site = createServer((_, response) => {
    response.writeHead(200, { "content-type": "text/html" })
    response.end(
      "<title>Page</title><body style='margin:0;background:linear-gradient(90deg,#f00,#00f)'><h1>Page</h1></body>"
    )
  })
  await new Promise<void>((done) => site!.listen(0, "127.0.0.1", done))
  const address = `http://127.0.0.1:${(site.address() as AddressInfo).port}/`

  // In the Flow free each Pane opens right of the one in front, so the
  // terminals and the browser stand in the order they opened.
  window = current = await startWindow({
    deviceScaleFactor: scale,
    files: FREE,
    look: STILL_BAR,
  })
  const { app, page } = window
  // The first terminal, printing all the while, as an Agent's would, and
  // keeping what it printed where the test counts it, until the test
  // leaves a file where it looks.
  const stop = join(window.dir, "stop")
  const printed = join(window.dir, "printed")
  const lines = () => textOf(printed).split("\n").length - 1
  const first = await newTerminal(page)
  await first.click()
  await page.keyboard.type(
    `while [ ! -e ${stop} ]; do date +%N | tee -a ${printed}; sleep 0.02; done`
  )
  await page.keyboard.press("Enter")

  const open = async (kind: string) => {
    await openNew(page, kind)
  }
  for (let i = 0; i < 2; i++) {
    await open("Terminal")
    const screen = page.getByRole("region", { name: "Terminal screen" })
    await expect(screen).toHaveCount(i + 2)
  }
  await open("Browser")
  const bar = page.getByRole("textbox", { name: "Address" })
  await bar.fill(address)
  await bar.press("Enter")
  await expect
    .poll(() =>
      app.evaluate(({ webContents }) =>
        webContents
          .getAllWebContents()
          .some((c) => c.getType() === "webview" && c.getTitle() === "Page")
      )
    )
    .toBe(true)
  // The keys go to the window from a terminal, not from the page.
  await page.getByRole("region", { name: "Terminal screen" }).nth(2).click()
  await page.keyboard.press("Alt+ArrowRight")
  await page.getByRole("region", { name: "Terminal screen" }).nth(2).click()
  await page.waitForTimeout(1000)
  const viewport = await page.evaluate(() => ({
    width: innerWidth,
    height: innerHeight,
    scale: devicePixelRatio,
  }))
  expect(viewport).toEqual({
    width: 1280,
    height: 800,
    scale: expect.closeTo(scale, 3),
  })

  const cdp = await page.context().newCDPSession(page)
  await within(cdp.send("Performance.enable"), "Performance.enable")
  const metrics = async (phase: string) => {
    const { metrics } = await within(
      cdp.send("Performance.getMetrics"),
      `${phase}: Performance.getMetrics`
    )
    return Object.fromEntries(metrics.map((m) => [m.name, m.value]))
  }
  await page.evaluate(install)
  // Whose work a trace sums up: the window's renderer, the pages' and the
  // GPU process's, by the pids the trace names them by.
  const { versions, ...pids } = await app.evaluate(
    ({ app, BrowserWindow, webContents }) => ({
      window: BrowserWindow.getAllWindows()[0].webContents.getOSProcessId(),
      pages: webContents
        .getAllWebContents()
        .filter((c) => c.getType() === "webview")
        .map((c) => c.getOSProcessId()),
      gpu: app.getAppMetrics().find((m) => m.type === "GPU")?.pid,
      versions: {
        electron: process.versions.electron,
        chrome: process.versions.chrome,
      },
    })
  )

  const phases: Record<string, Phase> = {}
  // The keys a phase pressed, counted as each is pressed.
  let pressed = 0
  /** Measures `act` as the phase `name`; a `still` one moves nothing, and
   * one without the `browser` has not its page on screen. */
  const measure = async (
    name: string,
    act: () => Promise<void>,
    { still = false, browser = true } = {}
  ) => {
    if (traced) await startTrace(cdp, name)
    const profile = profiled.includes(name)
    if (profile) {
      await within(cdp.send("Profiler.enable"), `${name}: Profiler.enable`)
      await within(
        cdp.send("Profiler.setSamplingInterval", { interval: 200 }),
        `${name}: Profiler.setSamplingInterval`
      )
      await within(cdp.send("Profiler.start"), `${name}: Profiler.start`)
    }
    // The window settles, and the trace reaches each of its processes.
    await page.waitForTimeout(300)
    await page.evaluate(reset, !still)
    await page.evaluate((mark) => console.timeStamp(mark), MARKS.start)
    const before = await metrics(name)
    const loadBefore = loadACore()
    const started = Date.now()
    pressed = 0
    await act()
    const steps = pressed
    const seconds = (Date.now() - started) / 1000
    const load = Math.max(loadBefore, loadACore())
    const after = await metrics(name)
    await page.evaluate((mark) => console.timeStamp(mark), MARKS.end)
    const counted = await page.evaluate(read)
    if (profile) {
      const { profile: taken } = await within(
        cdp.send("Profiler.stop"),
        `${name}: Profiler.stop`
      )
      writeFileSync(
        test.info().outputPath(`${name}.cpuprofile`),
        JSON.stringify(taken)
      )
    }
    const trace = traced
      ? summarise(
          await stopTrace(
            cdp,
            name,
            keep ? test.info().outputPath(`${name}.trace.json`) : undefined
          ),
          pids
        )
      : null
    // What each number stands on.
    expect(counted.terminals, `${name}: the terminals found`).toHaveLength(3)
    if (browser)
      expect(
        counted.trail.length,
        `${name}: the reads that found the browser's slot showing`
      ).toBeGreaterThan(0)
    if (trace && !still)
      expect(trace.moving.frames, `${name}: moving frames`).toBeGreaterThan(0)
    for (const [part, found] of Object.entries(counted.hooked))
      expect(
        found,
        `${name}: the ${part} whose drawings it counts`
      ).toBeGreaterThan(0)
    phases[name] = {
      seconds,
      steps,
      load,
      perSecond: perSecondOf(before, after),
      counted,
      trace,
    }
  }

  /** Measures the still phase `name`, `ms` long, again while a Mark
   * played its trick in it, up to three times in all: the trick's frames
   * are no still window's (#738), and the logo plays one about every half
   * minute, so the next try finds it still. */
  const measureStill = async (
    name: string,
    { ms = 3000, browser = true } = {}
  ) => {
    for (let tries = 1; ; tries++) {
      await measure(name, () => page.waitForTimeout(ms), {
        still: true,
        browser,
      })
      if (phases[name].counted.marks === 0 || tries === 3) return
    }
  }

  /** Presses `key` in the window, counted as the phase's. */
  const inWindow = async (key: string) => {
    pressed += 1
    await page.keyboard.press(key)
  }
  // A key goes where the keyboard is: to the browser's page when it has
  // the focus, as the keyboard sends it there, so main's
  // `before-input-event` takes Banda's keys from it; else to the window.
  // Where it went.
  const press = async (key: string) => {
    pressed += 1
    const held = key.split("+")
    const keyCode = held.pop()!.replace(/^(Arrow|Key)/, "")
    const modifiers = held.map(
      (each) => each.toLowerCase() as "alt" | "control" | "shift"
    )
    if (await pressInPage(app, keyCode, modifiers, { focused: true }))
      return "page"
    await page.keyboard.press(key)
    return "window"
  }
  const presses = async (keys: string[], gap = 700) => {
    const went: string[] = []
    for (const key of keys) {
      went.push(await press(key))
      await page.waitForTimeout(gap)
    }
    return went
  }

  const terminal = (n: number) =>
    page.getByRole("region", { name: "Terminal screen" }).nth(n)
  // The last terminal, on screen, prints too while the phase lasts: whole
  // lines, coloured in part, so its screen scrolls as an Agent's does. It
  // keeps what it printed in a file of its own, so the first terminal's
  // lines alone show the hidden one printed.
  const shownPrinted = join(window.dir, "printed-on-screen")
  const shownLines = () => textOf(shownPrinted).split("\n").length - 1
  await page.keyboard.type(
    `while [ ! -e ${stop} ]; do printf '\\033[1;32m%s\\033[0m %s\\n' $(date +%N) 'compiling the quick brown fox, which jumps over the lazy dog' | tee -a ${shownPrinted}; sleep 0.02; done`
  )
  await page.keyboard.press("Enter")
  /** Quiet from here: what the window costs by itself, and its moves. The
   * terminals stop printing, as what they printed shows: hidden, the first
   * draws nothing either way. */
  const quiet = async () => {
    writeFileSync(stop, "")
    await terminal(2).click()
    await expect(async () => {
      const before = [lines(), shownLines()]
      await page.waitForTimeout(500)
      expect([lines(), shownLines()]).toEqual(before)
    }).toPass({ timeout: 15_000 })
    // What each terminal runs now has stood, and the engine keeps it as
    // its name (ADR 0143, decision 5): that is the last of their work.
    await expect(async () => {
      const before = named()
      await page.waitForTimeout(1500)
      expect(named()).toEqual(before)
    }).toPass({ timeout: 15_000 })
    // Nothing has the keyboard, so no cursor blinks: a focused terminal's
    // blink is the working phase's (ADR 0088, decision 1).
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
  }
  /** Waits for the Marks to be still: none changed its drawing for half a
   * second. */
  const marksStill = () =>
    expect(async () => {
      const before = (await page.evaluate(read)).marks
      await page.waitForTimeout(500)
      expect((await page.evaluate(read)).marks).toBe(before)
    }).toPass({ timeout: 15_000 })
  // A Mark playing its trick in a phase that moves adds frames of its own,
  // each laid out as it draws, so the phase counts the trick's work with
  // the move's (#738): it is measured once more, once the trick is over.
  // The logo plays its next one 22 s later at the soonest (banda-mark.tsx),
  // so the second try finds none. Each phase leaves the Tiling as it found
  // it, and starts from the last terminal, beside the browser, which has
  // the focus for the moves.
  const moves = async (name: string, act: () => Promise<void>) => {
    for (let tries = 1; ; tries++) {
      await terminal(2).click()
      await measure(name, act)
      if (phases[name].counted.marks === 0 || tries === 2) return
      await marksStill()
    }
  }
  return {
    page,
    phases,
    lines,
    shownLines,
    measure,
    measureStill,
    moves,
    inWindow,
    presses,
    terminal,
    quiet,
    /** Reports the phases `owned`, those this test measures. */
    report: (owned: string[]) => report(scale, versions, phases, owned),
  }
}

test.describe("how the Tiling moves, against motion-budget.json", () => {
  test("printing, and quiet", async () => {
    test.setTimeout(40_000)
    const { lines, measureStill, phases, quiet, report, shownLines } =
      await start()
    const printedBefore = lines()
    const shownBefore = shownLines()
    await measureStill("printing")
    expect(lines() - printedBefore, "the lines printed").toBeGreaterThan(10)
    expect(
      shownLines() - shownBefore,
      "the lines printed on screen"
    ).toBeGreaterThan(10)
    expect(
      phases.printing.counted.terminals[2].draws[0],
      "printing: the last terminal's draws on screen"
    ).toBeGreaterThan(0)
    await quiet()
    await measureStill("quiet")
    // The clock stops while nothing moves (ADR 0088, decision 3): a hard
    // gate, whatever the budget file's mode.
    expect(phases.quiet.counted.callbacks, "quiet: animation frames").toBe(0)
    report(["printing", "quiet"])
  })

  test("the moves", async () => {
    test.setTimeout(90_000)
    const { inWindow, moves, page, phases, presses, quiet, report, terminal } =
      await start()
    await quiet()
    // Through the widths short of the whole screen, and back: the browser
    // beside it stays in sight.
    await moves("width", async () => {
      await presses([
        "Control+Alt+ArrowLeft",
        "Control+Alt+ArrowRight",
        "Control+Alt+ArrowRight",
        "Control+Alt+ArrowLeft",
        "Control+Alt+ArrowLeft",
        "Control+Alt+ArrowRight",
      ])
    })
    // To the first terminal and back to the browser, its page sliding out
    // and in, and from the page to the last terminal.
    let went: string[] = []
    await moves("focus", async () => {
      went = await presses([
        "Alt+ArrowLeft",
        "Alt+ArrowLeft",
        "Alt+ArrowRight",
        "Alt+ArrowRight",
        "Alt+ArrowRight",
        "Alt+ArrowLeft",
      ])
    })
    // The last key went from the page, and reached the window: the last
    // try's, as the counts are.
    expect(went.at(-1)).toBe("page")
    // Each key drew again the two Tiles the focus moved between, as it must
    // to show it: the probe counts React's drawings.
    expect(phases.focus.counted.renders.tiles, "focus: Tiles drawn again").toBe(
      2 * phases.focus.steps
    )
    await expect(
      terminal(2).locator("xpath=ancestor::section[@data-tile][1]")
    ).toHaveAttribute("data-focused", "true")
    await moves("maximize", async () => {
      await presses(["Alt+KeyF", "Alt+KeyF", "Alt+KeyF", "Alt+KeyF"])
    })
    await moves("workspace", async () => {
      await presses([
        "Alt+PageDown",
        "Alt+PageUp",
        "Alt+PageDown",
        "Alt+PageUp",
      ])
    })
    const overview = page.getByRole("dialog", { name: "Overview" })
    await moves("overview", async () => {
      for (let i = 0; i < 2; i++) {
        await inWindow("Alt+KeyO")
        await expect(overview).toBeVisible()
        await page.waitForTimeout(900)
        await inWindow("Escape")
        await expect(overview).toBeHidden()
        await page.waitForTimeout(900)
      }
    })
    report(["width", "focus", "maximize", "workspace", "overview"])
  })

  test("the sidebar, and the window settled", async () => {
    test.setTimeout(50_000)
    const { inWindow, measure, measureStill, page, phases, quiet, report } =
      await start()
    await quiet()
    // The sidebar list as an Agent's day moves it (ADR 0098, S5c): ten
    // Threads at work; six that call come while the pointer is away; one,
    // open in a Pane, archived by its key; and eight changes under the
    // pointer, four done, two archived on another machine and two come,
    // which wait for it to leave. A row that comes fades in, by CSS, and
    // the list has no motion of its own besides.
    const sidebar = sidebarOf(page)
    const rows = sidebar.getByRole("tabpanel").locator("[data-row]")
    const row = (title: string) => rows.filter({ hasText: title })
    for (let i = 1; i <= 10; i++) await send(window, `wait ${i}`)
    await send(window, "read me")
    call(window, "agents.read", { thread: threadNamed(window, "read me")!.id })
    await row("read me").click()
    const opened = page.getByRole("region", { name: "read me", exact: true })
    await expect(opened).toHaveAttribute("data-focused", "true")
    await leaveSidebar(page)
    await measure("sidebar", async () => {
      for (let i = 1; i <= 6; i++) await send(window, `call ${i}`)
      await expect(rows.filter({ hasText: /call \d/ })).toHaveCount(6)
      // By its key: its card goes at once.
      await inWindow("Alt+KeyS")
      await expect(opened).toBeHidden()
      await expect(row("read me")).toHaveCount(0)
      // With the pointer on the list, its order stays while the eight
      // changes come: what left goes at once, and what comes waits.
      await rows.first().hover()
      for (let i = 1; i <= 4; i++)
        call(window, "agents.send", {
          thread: threadNamed(window, `wait ${i}`)!.id,
          text: "go",
          steer: true,
        })
      for (const title of ["call 1", "call 2"])
        call(window, "agents.archive", {
          thread: threadNamed(window, title)!.id,
        })
      await send(window, "call 7")
      await send(window, "call 8")
      await expect
        .poll(() =>
          [1, 2, 3, 4].map(
            (i) => threadNamed(window, `wait ${i}`)?.latest?.state
          )
        )
        .toEqual(["done", "done", "done", "done"])
      await expect(
        sidebar.getByRole("tab", { name: /^Archive/ })
      ).toHaveAccessibleName("Archive, 3")
      await expect(rows.filter({ hasText: /call [12]/ })).toHaveCount(0)
      expect(await row("call 7").count(), "sidebar: a call come, held").toBe(0)
      // The pointer leaves: what waited is drawn.
      await leaveSidebar(page)
      await expect(row("call 7")).toHaveCount(1)
      await page.waitForTimeout(800)
    })
    // A hard gate, whatever the budget file's mode: the list reads no layout
    // of its own in a frame. The Tiling and the browser's page read theirs
    // in the same ticks, as the archived Thread's Pane closes: those are not
    // the sidebar's, warn as sidebar.ticks.readsPerSecond, and #1292 tracks
    // them. The phase's long animation frames are soft in motion-budget.json:
    // that Pane closing blocks one frame for 130-200 ms of its own (#1293),
    // and the machine's load makes more.
    expect(
      phases.sidebar.counted.sidebarReads,
      "sidebar: its layout read in a frame"
    ).toBe(0)
    // Once its rows have come, the list plays nothing of its own, whatever
    // the Marks do: the Threads that work and
    // call still tell their news, so the window asks for no frame but
    // theirs; a cut text's fade is no motion either, its timeline being the
    // text's own scroll, which stands still (ADR 0098, S6b). The toasts
    // leave first: Sonner asks for a frame as each goes, which is neither
    // the list's nor a Mark's.
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
    await expect(toastsOf(page).getByRole("listitem")).toHaveCount(0, {
      timeout: 30_000,
    })
    await measureStill("settled")
    const list = sidebar.getByRole("tabpanel")
    const own = await list.evaluate(
      (one) =>
        one.getAnimations({ subtree: true }).filter((animation) => {
          const target = (animation.effect as KeyframeEffect | null)?.target
          return !target?.closest(
            "[data-slot=banda-mark], [data-slot=fade-text]"
          )
        }).length
    )
    expect(own, "settled: the list's own animations").toBe(0)
    if (phases.settled.counted.marks === 0)
      expect(
        phases.settled.counted.callbacks,
        `settled: animation frames${phases.settled.counted.stacks.map((stack) => `\n-- asked for at:\n${stack}`).join("")}`
      ).toBe(0)
    report(["sidebar", "settled"])
  })

  test("the Marks, and Agents at work", async () => {
    test.setTimeout(180_000)
    const { measureStill, page, phases, quiet, report } = await start()
    await quiet()
    const sidebar = sidebarOf(page)
    // The Marks, as their Threads take the Tiling over, on an empty list:
    // 5 Open and 2 Asks cards in the Inbox, 3 on Later's tab, and the bar's
    // Mark asking, all in Work, the Project the terminals opened in. Between
    // news a Mark asks for no tick: its loops play as CSS (ADR 0099,
    // decision 4), held and stepped 12 times a second (ADR 0117). Each
    // Thread starts as the Person starts one: the first from the New Thread
    // Work opened with, beside the terminals since, the rest from
    // Alt+Enter's.
    await expect(
      sidebar.getByRole("tabpanel").locator("[data-row]")
    ).toHaveCount(0)
    const composer = page
      .getByRole("region", { name: "New Task" })
      .getByRole("textbox", { name: "Message to Fake AI" })
    const rowOf = (text: string) =>
      sidebar.getByRole("option", { name: new RegExp(text) })
    // Each answered while the Person looks at it: it calls no one.
    const hellos = Array.from({ length: 8 }, (_, i) => `hello ${i + 1}`)
    for (const [i, text] of hellos.entries()) {
      if (i === 0) {
        await composer.fill(text)
        await composer.press("Enter")
      } else await startAgent(page, text)
      const thread = page.getByRole("region", { name: text, exact: true })
      await expect(thread.getByText(`You said: ${text}`)).toBeVisible()
      await expect
        .poll(() => threadNamed(window, text)?.latest?.state)
        .toBe("done")
      await expect(rowOf(text).getByRole("img", { name: "Open" })).toBeVisible()
    }
    // Three put off for an hour, to Later's tab.
    for (const text of hellos.slice(5))
      call(window, "agents.later", {
        thread: threadNamed(window, text)!.id,
        until: Date.now() + 3_600_000,
      })
    await expect(
      sidebar.getByRole("tab", { name: /^Later/ })
    ).toHaveAccessibleName("Later, 3")
    // Two that ask, the bar's Mark with them.
    for (const text of ["please ask first 1", "please ask first 2"]) {
      const thread = await startAgent(page, text)
      await expect(
        thread.getByRole("group", { name: "Run a check" })
      ).toBeVisible()
    }
    for (const text of hellos.slice(0, 5))
      await expect(rowOf(text)).toBeVisible()
    const asking = sidebar.getByRole("img", { name: "Asks you" })
    await expect(asking).toHaveCount(2)
    const logo = page
      .getByRole("button", { name: /^Banda(:|$)/ })
      .locator('[data-slot="banda-mark"]')
    await expect(logo).toHaveAttribute("data-look", "asking")
    // Nothing has the keyboard or the pointer, and no news plays: the Marks
    // only live.
    await leaveSidebar(page)
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
    await expect(page.locator("[data-news]")).toHaveCount(0)
    await expect(asking.first()).toHaveAttribute("data-loop", "asking")
    // The window settles first: windows a little longer than use-live.ts
    // holds what the engine says for a hidden Tile (`HELD.hidden`, 5 s)
    // are counted, until one counts no tick. The ticks before it are, we
    // suspect, what the Threads just started said, drawn on a tick once that
    // hold is over, which is no Mark's: not proven.
    await expect
      .poll(
        async () => {
          // Two in a row: what came in the first is drawn in the second.
          let callbacks = 0
          for (let turn = 0; turn < 2 && callbacks === 0; turn++) {
            await page.evaluate(reset, false)
            await page.waitForTimeout(HELD_HIDDEN_MS + 200)
            callbacks = (await page.evaluate(read)).callbacks
          }
          return callbacks
        },
        {
          message: "marks: a window with no animation frame, settling",
          timeout: 60_000,
          intervals: [0],
        }
      )
      .toBe(0)
    await measureStill("marks", { ms: 5000, browser: false })
    // A hard gate, whatever the budget file's mode; where it fails, the
    // first ticks asked for say by whom.
    const asked = phases.marks.counted.stacks
    expect(
      phases.marks.counted.callbacks,
      `marks: animation frames${asked.map((stack) => `\n-- asked for at:\n${stack}`).join("")}`
    ).toBe(0)
    /** The phase `name`'s Marks in view, held and stepped (ADR 0117): their
     * loops are `looks`', and each steps 6 to 13 times a second. */
    const stepsOf = async (
      name: "marks" | "agents",
      looks: Shown[],
      { foot = false } = {}
    ) => {
      await leaveSidebar(page)
      await page.evaluate(() => (document.activeElement as HTMLElement).blur())
      await expect(page.locator("[data-news]")).toHaveCount(0)
      let stepped = await steppedOf(sidebar)
      if (foot) {
        // More three-line cards than the list shows: the Marks at its foot,
        // scrolled to, count too. Out of view, a Mark waits.
        await sidebar
          .locator('[data-slot="scroll-area-viewport"]')
          .evaluate((list) => (list.scrollTop = list.scrollHeight))
        await page.waitForTimeout(500)
        const more = await steppedOf(sidebar)
        const byName = new Map(stepped.map((loop) => [loop.name, loop]))
        for (const loop of more) {
          const was = byName.get(loop.name)
          byName.set(
            loop.name,
            was
              ? {
                  name: loop.name,
                  count: Math.max(was.count, loop.count),
                  held: was.held && loop.held,
                  steps: Math.max(was.steps, loop.steps),
                }
              : loop
          )
        }
        stepped = [...byName.values()].sort((a, b) =>
          a.name.localeCompare(b.name)
        )
      }
      phases[name]!.stepped = stepped
      expect(
        stepped.map((loop) => loop.name),
        `${name}: the Marks' loops in view`
      ).toEqual(expect.arrayContaining(animationsOf(looks)))
      for (const loop of stepped) {
        expect(loop.held, `${name}: ${loop.name} held`).toBe(true)
        expect(
          loop.steps,
          `${name}: ${loop.name}'s steps a second`
        ).toBeGreaterThanOrEqual(STEPS_AT_LEAST)
        expect(
          loop.steps,
          `${name}: ${loop.name}'s steps a second`
        ).toBeLessThanOrEqual(STEPS_AT_MOST)
      }
    }
    /** The frames the window showed for the phase `name`'s Marks (ADR 0117,
     * decision 6): their loops step 12 times a second, all at once, not on
     * every refresh of the screen. Beside them, the two Threads that ask
     * each draw their clock once a second, and a little more draws: 15 a
     * second here. */
    const framesOf = (name: "marks" | "agents") => {
      if (traced)
        expect(
          phases[name]!.trace?.viz?.perSecond,
          `${name}: the frames shown a second`
        ).toBeLessThanOrEqual(20)
    }
    framesOf("marks")
    // Their loops, held and stepped. Beside the two that ask, a Thread at
    // work, one done that the Person did not see and one that failed, so the
    // loops move every part a row's mark has. Woke's bells ring on the bar's
    // Mark, and marks.spec looks at them there.
    await expect(
      (await startAgent(page, "wait done")).getByText("Waiting.")
    ).toBeVisible()
    await expect(
      (await startAgent(page, "wait on")).getByText("Waiting.")
    ).toBeVisible()
    finish(window, "wait done")
    call(window, "agents.send", {
      thread: threadNamed(window, "hello 1")!.id,
      text: "fail now",
    })
    for (const [text, name] of [
      ["wait on", "Working"],
      ["wait done", "Done"],
      ["hello 1", "Failed"],
    ] as const)
      await expect(rowOf(text).getByRole("img", { name })).toBeVisible()
    // The one at work's doing moves on as its Agent does, so its loops are
    // held and stepped here, but named in the agents phase, where each doing
    // stays.
    await stepsOf("marks", ["asking", "failed", "done"])

    // Ten more Threads at work, each doing a thing of its own, as the engine
    // says it (ADR 0099, step 3), started from outside the window, all on
    // Working's tab: a working phase, nothing moving but the Marks, which
    // show what each does by their loops alone. ADR 0088's working allowance
    // is two ticks a second (decision 1); between news a working Mark asks
    // for none.
    const doings = [
      ["think", "doing think about it"],
      ["read", "doing read card.ts"],
      ["search", "doing search standOf"],
      ["edit", "doing edit status.ts"],
      ["execute", "doing execute pnpm test"],
      ["fetch", "doing fetch docs.rs"],
      ["reply", "doing reply Here it is"],
      ["other", "doing other Skill"],
      ["compacting", "doing compact"],
      ["limit", "limit wait"],
    ] as const
    for (const [, text] of doings)
      call(window, "agents.send", { harness: "fake", text, settings: null })
    const tab = (name: RegExp) => sidebar.getByRole("tab", { name })
    await tab(/^Working/).click()
    for (const [doing, text] of doings)
      await expect(
        rowOf(text).getByRole("img", { name: "Working" })
      ).toHaveAttribute("data-doing", doing, { timeout: 15_000 })
    await leaveSidebar(page)
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
    await expect(page.locator("[data-news]")).toHaveCount(0)
    await expect
      .poll(
        async () => {
          // Two in a row: what came in the first is drawn in the second.
          let callbacks = 0
          for (let turn = 0; turn < 2 && callbacks === 0; turn++) {
            await page.evaluate(reset, false)
            await page.waitForTimeout(HELD_HIDDEN_MS + 200)
            callbacks = (await page.evaluate(read)).callbacks
          }
          return callbacks
        },
        {
          message: "agents: a window with no animation frame, settling",
          timeout: 60_000,
          intervals: [0],
        }
      )
      .toBe(0)
    await measureStill("agents", { ms: 5000, browser: false })
    expect(
      phases.agents.counted.callbacks / phases.agents.seconds,
      `agents: animation frames a second${phases.agents.counted.stacks.map((stack) => `\n-- asked for at:\n${stack}`).join("")}`
    ).toBeLessThanOrEqual(2)
    framesOf("agents")
    await stepsOf(
      "agents",
      doings.map(([doing]) => doing),
      { foot: true }
    )
    report(["marks", "agents"])
  })
})
