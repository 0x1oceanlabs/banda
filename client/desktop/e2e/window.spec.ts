import { spawnSync } from "node:child_process"
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  draftTask,
  headerShows,
  newTile,
  startWindow,
  textOf,
  type Window,
  openWork,
} from "./window"
import { newArc } from "./arc"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Person makes a Project, starts a Thread in it, and works with it", async () => {
  window = await startWindow()
  const { page } = window
  // A checkout is Banda Local (ADR 0033); its profile stays beside the
  // engine's.
  expect(
    await window.app.evaluate(({ app }) => [
      app.getName(),
      app.getPath("userData"),
    ])
  ).toEqual(["Banda Local", join(window.dir, "state", "window")])

  await expect(page.locator("[data-draft]")).toBeVisible()
  // Its window is titled as the app is named, though its page signs
  // "Banda" (ADR 0141, decision 5).
  expect(await page.title()).toBe("Banda")
  await expect
    .poll(async () =>
      (await window.app.browserWindow(page)).evaluate((shown) =>
        shown.getTitle()
      )
    )
    .toBe("Banda Local")
  await page.screenshot({ path: "test-results/0-welcome.png" })
  const { thread, composer } = await draftTask(window)
  await expect(
    page.getByRole("region", { name: "New", exact: true })
  ).toBeVisible()
  await expect(composer).toBeFocused()
  await expect(
    thread.getByRole("button", { name: "Project: Work" })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/1-first-project.png" })
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect(page.getByRole("region", { name: "hello" })).toBeVisible()
  // Once started, the Thread's Project is its own.
  await expect(thread.getByRole("button", { name: /^Project:/ })).toBeHidden()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar.getByRole("option", { name: /hello/ })).toBeVisible()

  await composer.fill("please ask first")
  await composer.press("Enter")
  // The Question waits on the composer, saying in words what it allows.
  const question = thread.getByRole("group", { name: "Run a check" })
  await expect(question).toContainText("Allow Fake AI to run a command?")
  // The Thread's Mark, and the bar's, say it asks the Person.
  const row = sidebar.getByRole("option", { name: /hello/ })
  await expect(row).toHaveAccessibleName(/, Asks, /)
  await expect(row).toContainText("Run a check")
  const mark = page.getByRole("button", { name: /^Banda(:|$)/ })
  await expect(mark).toHaveAccessibleName(/Asks you/)
  // In its header, Threads' Mark stands in the icon's place, before its
  // title and its Project's sign (ADR 0031; ADR 0062, decision 17).
  const head = thread.locator("header").first()
  await expect(head.getByRole("img", { name: "Asks you" })).toHaveClass(
    /\bsize-4\b/
  )
  expect(await headerShows(thread)).toEqual([
    "mark",
    "hello",
    "project",
    "buttons",
  ])
  await page.screenshot({ path: "test-results/2-question.png" })
  await question.getByRole("button", { name: "Allow", exact: true }).click()
  await expect(thread.getByText("The check passed.")).toBeVisible()
  // The turn ended: its work folds behind how long it took. Its fold may
  // come a moment after its last words, and openWork takes the last fold,
  // which till then is the first turn's (#1740).
  await expect(question).toBeHidden()
  await expect(
    thread.getByRole("button", { name: /^Worked for .*ran a command/ })
  ).toBeVisible()
  await openWork(thread)
  // Answered, it is its line: what was asked over what was decided (#3439).
  await expect(
    thread.locator("[data-answered=allowed]", { hasText: "Run a check" })
  ).toBeVisible()
  // The Person watched it finish, so nothing calls for them, its Mark in
  // the header neither.
  await expect(row).not.toHaveAccessibleName(/, Asks, /)
  await expect(mark).toHaveAccessibleName("Banda")
  await expect(head.getByRole("img", { name: "Asks you" })).toHaveCount(0)
  await page.screenshot({ path: "test-results/3-answered.png" })

  // Alt+Enter opens another New Task over the first, whose line leads back.
  await page.keyboard.press("Alt+Enter")
  const second = page.getByRole("region", { name: "New", exact: true })
  await expect(second).toBeVisible()
  await expect(
    second.getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeFocused()
  await expect(thread).toBeHidden()
  await sidebar.getByRole("option", { name: /hello/ }).click()
  await expect(thread.getByText("The check passed.")).toBeVisible()
})

test("a page whose process is killed loads again, as it was (#343)", async () => {
  window = await startWindow()
  const { app, page } = window
  const { composer } = await draftTask(window)
  // Of News with nothing in them only one stays (#5795).
  await composer.fill("words")
  await newTile(page)

  // Killed from outside, as Banda Dev's was: the window had its colour
  // alone, its engine running behind it.
  const pid = await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]!.webContents.getOSProcessId()
  )
  process.kill(pid, "SIGKILL")
  await expect
    .poll(() =>
      app.evaluate(({ BrowserWindow }) =>
        BrowserWindow.getAllWindows()[0]!.webContents.getOSProcessId()
      )
    )
    .not.toBe(pid)
  // Playwright's page stays the crashed one: the page loaded again is
  // read through main.
  const shown = () =>
    app.evaluate(({ BrowserWindow }) =>
      BrowserWindow.getAllWindows()[0]!.webContents.executeJavaScript(
        `document.querySelectorAll('section[data-tile][aria-label="New"]').length`
      )
    )
  await expect.poll(shown).toBe(2)
  await expect
    .poll(() => textOf(join(window.dir, "state/logs/window.log")))
    .toContain("the page's process ended: killed, code 9; free")
})

test("the engine dies mid-work, comes back, and the Thread goes on", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  await composer.fill("half a thought")
  const first = window.engine()!
  process.kill(first, "SIGKILL")
  await expect.poll(() => window.engine() ?? first).not.toBe(first)

  await expect(composer).toHaveText("half a thought")
  await composer.fill("after the break")
  await composer.press("Enter")
  await expect(thread.getByText("You said: after the break")).toBeVisible()
  await expect(thread.getByText("You said: hello")).toBeVisible()
})

test("this machine's engine dies: its Pane says so as another machine's does, a message sent meanwhile waits, and goes once the engine is back (ADR 0124)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  // Each death in a row has main wait longer before it starts the engine
  // again: after the fifth, 8 s, in which the window stays. A connection
  // back within 3 s was never out of reach.
  let last: number | undefined
  for (let died = 0; died < 5; died++) {
    await expect.poll(() => window.engine()).not.toBe(last)
    await expect.poll(() => window.engine()).toBeDefined()
    last = window.engine()!
    process.kill(last, "SIGKILL")
  }
  const pill = thread.locator("[data-machine-pill]")
  await expect(pill).toContainText("Banda is restarting on this machine", {
    timeout: 10_000,
  })
  // The bar says nothing of it: the pill does.
  await expect(page.getByText("Reconnecting…")).toHaveCount(0)

  // Send waits for this machine, by the same words as for another.
  await composer.fill("after the break")
  await thread.getByRole("button", { name: "Send when back" }).click()
  const waits = thread.getByRole("list", {
    name: "Waiting for Banda on this machine",
  })
  await expect(waits).toContainText("after the break")
  await expect(pill).toContainText("1 waiting")

  // Back, the pill goes and the message does, once.
  await expect(pill).toHaveCount(0, { timeout: 30_000 })
  await expect(thread.getByText("You said: after the break")).toBeVisible()
  await expect(waits).toHaveCount(0)
  await expect(thread.getByRole("button", { name: "Send" })).toBeVisible()
})

test("this machine's engine stopped by anything but Quit Banda leaves the window up: its Pane says it is stopped, and Start starts it (ADR 0124, decision 9)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  // Stopped as its unit would be by hand, not by `banda stop`.
  process.kill(window.engine()!, "SIGTERM")
  const pill = thread.locator("[data-machine-pill]")
  await expect(pill).toContainText("Banda is stopped on this machine")
  // It is not started again by itself.
  await page.waitForTimeout(1_500)
  expect(window.engine()).toBeUndefined()
  await expect(
    thread.getByRole("button", { name: "Send when back" })
  ).toBeVisible()

  await pill.getByRole("button", { name: "Start" }).click()
  await expect(pill).toHaveCount(0, { timeout: 30_000 })
  expect(window.engine()).toBeDefined()
  await composer.fill("after the stop")
  await composer.press("Enter")
  await expect(thread.getByText("You said: after the stop")).toBeVisible()
})

test("the window comes in at its engine's door as a device this machine paired by itself, and its page holds no owner secret (ADR 0124, decision 5)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  // What the desktop hands the page: the door, the device and the host
  // key the engine must prove; never the secret.
  const at = await page.evaluate(() =>
    (
      globalThis as unknown as { banda: { engine: () => Promise<object> } }
    ).banda.engine()
  )
  expect(Object.keys(at).sort()).toEqual(["door", "url"])
  const { door } = at as { door: { device: string; hostKey: string } }
  // This machine paired the window itself, once, as its own.
  const listed = JSON.parse(window.banda("devices", "list")).ok
  expect(listed.host_key).toBe(door.hostKey)
  expect(listed.devices).toMatchObject([
    { id: door.device, kind: "desktop", here: true, origin: "app://banda" },
  ])
  // The desktop signs the page's hello to that door, and nothing else.
  const signs = (message: string) =>
    page.evaluate(
      (message) =>
        (
          globalThis as unknown as {
            banda: { sign: (message: string) => Promise<string> }
          }
        ).banda
          .sign(message)
          .then(
            () => "signed",
            () => "refused"
          ),
      message
    )
  expect(await signs("pay Bob")).toBe("refused")
  expect(
    await signs(`banda-door/hello/1\nn\n${door.hostKey}\nhttps://x.example\nm`)
  ).toBe("refused")
  // And the window works through it.
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  // Its engine restarts: paired again by the same key, the same device.
  const first = window.engine()!
  process.kill(first, "SIGKILL")
  await expect.poll(() => window.engine() ?? first).not.toBe(first)
  await composer.fill("after the break")
  await composer.press("Enter")
  await expect(thread.getByText("You said: after the break")).toBeVisible()
  const again = JSON.parse(window.banda("devices", "list")).ok
  expect(again.devices).toHaveLength(1)
  expect(again.devices[0].id).toBe(door.device)
})

test("this machine joins a network that knows its window by another id, and the window, paired anew, works on as that device (ADR 0164; #2775)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const deviceNow = () =>
    page.evaluate(() =>
      (
        globalThis as unknown as {
          banda: { engine: () => Promise<{ door: { device: string } }> }
        }
      ).banda
        .engine()
        .then((at) => at.door.device)
    )
  const first = await deviceNow()
  const here = JSON.parse(window.banda("devices", "list")).ok as {
    host_key: string
    devices: { key: string }[]
  }
  // Another machine paired this window first, by its key, as an Add by
  // its invitation does, then admits this machine, which joins it.
  const other = newArc()
  let moved: string
  try {
    const on = (method: string, params: object) =>
      JSON.parse(
        other.banda("call", method, "--params", JSON.stringify(params))
      ).ok
    // Its engine starts as a start is asked for, as arc's does.
    writeFileSync(join(other.bin, "start"), "")
    const answers = () => {
      try {
        return Array.isArray(on("network.log", {}))
      } catch {
        return false
      }
    }
    await expect.poll(answers, { timeout: 20_000 }).toBe(true)
    moved = on("network.add", {
      key: here.devices[0]!.key,
      name: "This window",
      kind: "desktop",
      // From the window's page, as an Add at that machine's door pairs it.
      origin: "app://banda",
    }).id
    expect(moved).not.toBe(first)
    const entries = on("network.admit", {
      host_key: here.host_key,
      name: "laptop",
    })
    window.banda(
      "call",
      "network.join",
      "--params",
      JSON.stringify({ entries })
    )
  } finally {
    other.close()
  }
  // This machine knows the window by the network's id now, and the window
  // reaches it as that device: its Panes work on.
  await expect.poll(deviceNow, { timeout: 15_000 }).toBe(moved)
  await composer.fill("after the join")
  await composer.press("Enter")
  await expect(thread.getByText("You said: after the join")).toBeVisible()
})

test("the window removed on its own machine is never shut out of it: its main pairs it again at once, by a new ID, and its Panes work on (ADR 0164, decisions 5 and 7; #3039)", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)
  const listed = () =>
    JSON.parse(window.banda("devices", "list")).ok.devices as {
      id: string
    }[]
  const [own] = listed()
  window.banda(
    "call",
    "network.remove",
    "--params",
    JSON.stringify({ device: own!.id })
  )
  const again = () => listed().map((one) => one.id)
  await expect.poll(again, { timeout: 15_000 }).toHaveLength(1)
  expect(again()).not.toContain(own!.id)
  await composer.fill("after the removal")
  await composer.press("Enter")
  await expect(thread.getByText("You said: after the removal")).toBeVisible()
})

test("no process of the window stays in the unit of what started it (ADR 0086, decision 7)", async () => {
  const systemd = spawnSync(
    "systemctl",
    ["--user", "show", "--property=Version", "--value"],
    { encoding: "utf8" }
  )
  test.skip(
    !systemd.stdout?.trim(),
    "no systemd of the user's here, as in CI's containers"
  )
  window = await startWindow()
  // The window's main process and every process under it: its helpers,
  // the engine and the engine's own.
  const under = (pid: number): number[] => [
    pid,
    ...spawnSync("pgrep", ["-P", String(pid)], { encoding: "utf8" })
      .stdout.split("\n")
      .filter(Boolean)
      .flatMap((child) => under(Number(child))),
  ]
  // None once the process has ended.
  const cgroupOf = (pid: number) => {
    try {
      return readFileSync(`/proc/${pid}/cgroup`, "utf8")
    } catch {
      return undefined
    }
  }
  const processes = under(window.app.process().pid!)
  // The walk found more than main: its helpers and the engine.
  expect(processes.length).toBeGreaterThan(3)
  // The tests run in the unit of the Agent or the shell that started them.
  const starter = cgroupOf(process.pid)
  expect(processes.filter((pid) => cgroupOf(pid) === starter)).toEqual([])
})
