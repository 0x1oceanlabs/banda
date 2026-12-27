/**
 * The update widget over every machine (ADR 0218): one line, a mark a
 * machine, this one's holding this window's app, one button for them
 * all, Settings → Machines' rows,
 * and the sidebar's other build opening it. What each engine says on
 * `updates.state` is answered here, on the page's own sockets: a
 * checkout's engine takes no update of its own. With `BANDA_E2E_SHOTS`,
 * pictures at 1440 and 728 wide, light and dark, the glass off.
 */
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { type Arc, newArc, put, shot, SHOTS, withArc } from "./arc"
import { openTask, toSection, type Window } from "./window"

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  window = arc = stopArc = undefined
})

const MINUTE = 60_000

/** What each engine says of its updates, by the machine's name: the day
 * of the plain-version mock (`docs/research/2026-12-01-plain-version`),
 * 1763 out today with two PRs, after 1751. */
function states(now: number): Record<string, object> {
  const newest = {
    newest: "0.1763.0",
    published: now - 20 * MINUTE,
    looked: now - 3 * MINUTE,
    // As the look read them in the release's notes.
    notes: { day: new Date(now).toISOString().slice(0, 10), prs: [1975, 1984] },
  }
  return {
    // This machine moved onto the newest between turns.
    laptop: {
      ...newest,
      running: "0.1763.0",
      built: newest.notes.day,
      updated: { from: "0.1751.0", at: now - 4 * MINUTE, idle: true },
      takes: "when-idle",
      // Its app, as its main said it: 1763 down.
      app: {
        name: "Banda Dev",
        running: "0.1751.0",
        always: true,
        phase: "ready",
        version: "0.1763.0",
      },
    },
    // arc has its copy in place and asks the Person, while two Threads
    // and a terminal run there.
    arc: {
      ...newest,
      running: "0.1751.0",
      built: "2026-11-28",
      ready: "0.1763.0",
      waits: { turns: 2, terminals: 1, person: true },
      takes: "ask",
    },
  }
}

/** Answers `updates.state` on every engine socket of the page from
 * `states`, by the machine its engine names in its welcome; and keeps
 * each `updates.restart` asked, answering it. The page asks for its
 * streams with its `hello`, before that welcome: those wait for it. */
async function answerUpdates(
  page: Page,
  asked: object[],
  said = states(Date.now())
) {
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    let name: string | undefined
    let welcomed = false
    // The streams asked before the welcome said which machine this is.
    const early: { id: number; message: string | Buffer }[] = []
    const state = (id: number, message: string | Buffer) => {
      const state = name !== undefined ? said[name] : undefined
      if (state)
        socket.send(JSON.stringify({ type: "piece", stream: id, data: state }))
      else engine.send(message)
    }
    engine.onMessage((message) => {
      const frame = JSON.parse(String(message)) as {
        type: string
        named?: { name: string }
      }
      socket.send(message)
      if (frame.type !== "welcome") return
      name = frame.named?.name
      welcomed = true
      for (const { id, message } of early.splice(0)) state(id, message)
    })
    socket.onMessage((message) => {
      const frame = JSON.parse(String(message)) as {
        type: string
        id: number
        method?: string
        params?: object
      }
      if (frame.type === "stream" && frame.method === "updates.state") {
        if (welcomed) state(frame.id, message)
        else early.push({ id: frame.id, message })
      } else if (frame.method === "updates.restart") {
        asked.push({ machine: name, ...frame.params })
        socket.send(JSON.stringify({ type: "result", id: frame.id, ok: {} }))
      } else engine.send(message)
    })
  })
  await page.reload()
}

/** Light or dark, the glass off, from now on. */
async function look(page: Page, dir: string, mode: "light" | "dark") {
  writeFileSync(
    join(dir, "config/look.toml"),
    `mode = "${mode}"\n[motion]\noff = true\n[desk]\nglass = false\n`
  )
  await expect(page.locator("html")).toHaveClass(
    mode === "dark" ? /\bdark\b/ : /^(?!.*\bdark\b)/,
    { timeout: 10_000 }
  )
}

test("the update widget shows every machine, updates them with one button that stops no Agent, and Settings → Machines says the same", async () => {
  test.setTimeout(240_000)
  arc = newArc()
  stopArc = await arc.start()
  const folder = join(arc.code.arc, "banda")
  put(arc.disk(folder), { "who.txt": "arc\n" })
  const project = JSON.parse(arc.banda("project", "add", folder)).ok
    .id as string
  // Two Agents work on arc.
  arc.send(project, "Fix the mermaid diagram test, wait")
  arc.send(project, "Port the runner image to 26.04, wait")
  const dir = mkdtempSync(join(tmpdir(), "banda-window-"))
  window = await withArc(arc, {
    dir,
    files: {
      "config/machine.toml": 'name = "laptop"\nicon = "laptop"\n',
    },
  })
  const { page } = window
  const asked: object[] = []
  await answerUpdates(page, asked)

  // The bar: its icon alone, a dot for what is ready.
  const icon = page.locator("[data-update]")
  await expect(icon).toHaveAttribute("data-update", "ready", {
    timeout: 30_000,
  })
  await expect(icon).toHaveAccessibleName("Banda Dev 1763 is ready")
  await expect(icon).toHaveText("")
  await icon.click()
  const popover = page.locator("[data-slot=popover-content][data-open]")
  await expect(popover.locator("[data-update-title]")).toHaveText(
    "Banda Dev 1763 is ready"
  )
  // One Update for both, and it says whom it waits for.
  await expect(popover.locator("[data-update-say]")).toHaveText(
    "This window restarts now, the rest once 2 Agents finish"
  )
  const update = popover.getByRole("button", { name: "Update" })
  await expect(update).toHaveCount(1)
  await expect(popover.getByRole("button")).toHaveCount(1)
  await expect(popover.locator('[data-machine="window"]')).toHaveCount(0)
  await expect(popover.locator('[data-machine="here"]')).toContainText("laptop")
  const there = popover.locator('[data-machine="arc"]')
  // A row's hover has the days of what it runs and goes to.
  await expect(there.getByText("arc", { exact: true })).toHaveAttribute(
    "title",
    /^1751 · 28 Nov( 2026)? → 1763 · (today|\d+ \w+)$/
  )
  await expect(popover).not.toContainText("Restart")
  await expect(popover).not.toContainText("New in")

  const shots = SHOTS ?? "test-results/updates"
  mkdirSync(shots, { recursive: true })
  const take = async (name: string) => {
    await page.mouse.move(5, 400)
    await page.waitForTimeout(400)
    await page.screenshot({ path: join(shots, `${name}.png`) })
  }
  for (const width of [1440, 728]) {
    await page.setViewportSize({ width, height: 900 })
    for (const mode of ["dark", "light"] as const) {
      // Closed by the pointer, so the popover opens again with no focus
      // ring drawn.
      if (await popover.isVisible()) await page.mouse.click(400, 600)
      await look(page, dir, mode)
      await icon.click()
      await expect(there).toBeVisible()
      await take(`widget-${width}-${mode}`)
    }
  }

  // One call a machine, and none stops an Agent.
  await page.setViewportSize({ width: 1440, height: 900 })
  await update.click()
  await expect
    .poll(() => asked)
    .toEqual([
      { machine: "laptop", wait: true },
      { machine: "arc", wait: true },
    ])
  await expect(page.getByRole("dialog", { name: /working/ })).toHaveCount(0)
  await take("updating-1440-light")
  await page.keyboard.press("Escape")

  // Settings → Machines: the same line, and the setting.
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Machines")
  await settings.getByRole("button", { name: /^arc / }).click()
  const arcUpdates = settings.locator('[data-key="arc.updates"]')
  await expect(arcUpdates).toContainText("1751 → 1763")
  await expect(arcUpdates.getByRole("button", { name: "Update" })).toBeVisible()
  await expect(
    arcUpdates.getByRole("combobox", { name: "Restart for updates on arc" })
  ).toContainText("Ask")
  await arcUpdates.scrollIntoViewIfNeeded()
  // Only the machines' rows: the ssh config's names below are this
  // computer's own.
  const machines = settings.getByRole("group", { name: "Other machines" })
  for (const mode of ["light", "dark"] as const) {
    await look(page, dir, mode)
    await page.mouse.move(5, 400)
    await page.waitForTimeout(400)
    const box = (await machines.boundingBox())!
    const rows = (await arcUpdates.boundingBox())!
    await page.screenshot({
      path: join(shots, `settings-1440-${mode}.png`),
      clip: {
        x: box.x - 16,
        y: box.y - 16,
        width: box.width + 32,
        height: rows.y + rows.height - box.y + 120,
      },
    })
  }
})

test("a Pane on arc, of another build with a newer Banda in place, says so and offers Update arc, which opens the widget at arc's row (ADR 0120, decision 7)", async () => {
  test.setTimeout(180_000)
  arc = newArc()
  stopArc = await arc.start()
  const folder = join(arc.code.arc, "banda")
  put(arc.disk(folder), { "who.txt": "arc\n" })
  const project = JSON.parse(arc.banda("project", "add", folder)).ok
    .id as string
  arc.send(project, "Bench the update")
  await expect
    .poll(
      () =>
        arc!.states(project).find(([one]) => one === "Bench the update")?.[1]
    )
    .toBe("done")
  const dir = mkdtempSync(join(tmpdir(), "banda-window-"))
  window = await withArc(arc, {
    dir,
    files: { "config/machine.toml": 'name = "laptop"\nicon = "laptop"\n' },
  })
  const { page } = window
  await answerUpdates(page, [])
  const thread = await openTask(page, "Bench the update")
  await expect(thread.getByText("You said: Bench the update")).toBeVisible()
  const pill = thread.locator("[data-machine-pill=arc]")
  // On this window's build, arc says nothing.
  await expect(pill).toHaveCount(0)
  // arc is of an older build than this window, as main tells it: a
  // checkout's arc runs the window's own.
  type Told = { state: string; own?: object }
  const hosts = await page.evaluate(() =>
    (
      globalThis as unknown as {
        banda: { hosts: { current: () => Promise<Told[]> } }
      }
    ).banda.hosts.current()
  )
  await window.app.evaluate(
    ({ BrowserWindow }, told) => {
      for (const one of BrowserWindow.getAllWindows())
        one.webContents.send("hosts.listen", told)
    },
    hosts.map((host: Told) =>
      host.state === "live"
        ? {
            ...host,
            version: "0.1.0-dev.640",
            own: { ...host.own, version: "0.1.0-dev.642" },
          }
        : host
    )
  )
  await expect(pill).toContainText("arc runs another build")
  await shot(page, "update-arc-pill")
  await pill.getByRole("button", { name: "Update arc" }).click()
  const popover = page.locator("[data-slot=popover-content][data-open]")
  await expect(popover.locator('[data-machine="arc"]')).toBeVisible()
  await expect(popover.getByRole("button", { name: "Update" })).toBeVisible()
  // arc alone, though this machine has one ready too.
  await expect(popover.locator("[data-update-say]")).toHaveText(
    "Updates arc once 2 Agents finish"
  )
})

test("Agents on arc that never pause are the Person's to stop: the clock has a dot, the line asks, and the button stops them (ADR 0222)", async () => {
  test.setTimeout(180_000)
  arc = newArc()
  stopArc = await arc.start()
  const dir = mkdtempSync(join(tmpdir(), "banda-window-"))
  window = await withArc(arc, {
    dir,
    files: { "config/machine.toml": 'name = "laptop"\nicon = "laptop"\n' },
  })
  const { page } = window
  const { laptop, arc: there } = states(Date.now())
  const asked: object[] = []
  await answerUpdates(page, asked, {
    laptop: { ...laptop, app: undefined },
    arc: {
      ...there,
      waits: { turns: 7, terminals: 0, person: false, gave_up: true },
      takes: "when-idle",
    },
  })
  const icon = page.locator("[data-update]")
  await expect(icon).toHaveAttribute("data-update", "waits", {
    timeout: 30_000,
  })
  await expect(icon.locator("[data-update-dot]")).toBeVisible()
  await icon.click()
  const popover = page.locator("[data-slot=popover-content][data-open]")
  await expect(popover.locator("[data-update-title]")).toHaveText(
    "1763 waits for 7 Agents on arc"
  )
  await expect(popover.locator("[data-update-say]")).toHaveText(
    "They don't pause · stop them to update"
  )
  for (const mode of ["dark", "light"] as const) {
    if (await popover.isVisible()) await page.mouse.click(400, 600)
    await look(page, dir, mode)
    await icon.click()
    await expect(popover).toBeVisible()
    await page.mouse.move(5, 400)
    await shot(page, `update-gave-up-${mode}`)
  }
  // It takes no click in its first second (ADR 0218, decision 3).
  await page.waitForTimeout(1_100)
  await popover.getByRole("button", { name: "Stop them and update" }).click()
  await expect.poll(() => asked).toEqual([{ machine: "arc", force: true }])
})
