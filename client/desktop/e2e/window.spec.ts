import { spawnSync } from "node:child_process"
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs"
import { join, resolve } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  addWork,
  threadNamed,
  call,
  toSection,
  addProject,
  agentAnswers,
  agentCalls,
  agentRuns,
  agentSays,
  bandaMenu,
  bytesUrl,
  cardTab,
  cardTask,
  CHROMIUM,
  clickNotice,
  countNotes,
  desktopOf,
  draftTask,
  FREE,
  git,
  GLASS,
  headerShows,
  leaveSidebar,
  lineOf,
  markFullAccess,
  nextCard,
  newTile,
  offered,
  openNew,
  openTerminal,
  placeOf,
  projectId,
  read,
  sendAndLeave,
  setInFront,
  setQuiet,
  startWindow,
  textOf,
  wallpaper,
  editorCaret,
  type Window,
  send,
  sidebarOf,
  terminalIn,
  toastsOf,
} from "./window"
import { newArc } from "./arc"

let window: Window

/** What the Person's message with `words` in it sent, as its Copy takes
 * it: the text as written, which its bubble draws as the box did. Polled,
 * as the clipboard is read after the press. */
function sent(thread: Locator, words: string) {
  const message = thread.locator("[data-slot=message]").filter({
    // A locator of the page's: one of the Thread's is not inside a message.
    has: window.page.locator("[data-slot=bubble]", { hasText: words }),
  })
  return async () => {
    // By keys, as its button shows only while the message is hovered;
    // the focus goes back where it was, as the test types on there.
    const was = await window.page.evaluateHandle(() => document.activeElement)
    try {
      await message
        .getByRole("button", { name: "Copy the message" })
        .press("Enter")
    } finally {
      await was.evaluate((el) => {
        if (el instanceof HTMLElement && el.isConnected) el.focus()
      })
      await was.dispose()
    }
    return window.app.evaluate(({ clipboard }) => clipboard.readText())
  }
}

/** Opens the latest turn's work, which folds once the turn is done. */
async function openWork(thread: Locator) {
  await thread
    .getByRole("button", { name: /^Worked for/ })
    .last()
    .click()
}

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

  await expect(page.getByRole("region", { name: "Arc" })).toBeVisible()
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
  await expect(page.getByRole("region", { name: "New Task" })).toBeVisible()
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
  // Project and its title (ADR 0031; ADR 0062, decision 17).
  const head = thread.locator("header").first()
  await expect(head.getByRole("img", { name: "Asks you" })).toHaveClass(
    /\bsize-4\b/
  )
  expect(await headerShows(thread)).toEqual([
    "mark",
    "project",
    "hello",
    "Asks now",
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
  // The Person watched it finish, so nothing calls for them: its Mark in
  // the header rests, faint.
  await expect(row).not.toHaveAccessibleName(/, Asks, /)
  await expect(mark).toHaveAccessibleName("Banda")
  await expect(head.getByRole("img", { name: "Nothing runs" })).toHaveClass(
    /\bopacity-40\b/
  )
  await page.screenshot({ path: "test-results/3-answered.png" })

  // Alt+Enter opens another New Task over the first, whose line leads back.
  await page.keyboard.press("Alt+Enter")
  const second = page.getByRole("region", { name: "New Task" })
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
  await draftTask(window)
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
        `document.querySelectorAll('section[data-tile][aria-label="New Task"]').length`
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

test("a failed turn says what to do, and Try again sends its message again", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("sign in please")
  await composer.press("Enter")
  await expect(thread.getByText("needs you to sign in.")).toBeVisible()
  await expect(
    thread.getByText("Sign in from a terminal, then try again.")
  ).toBeVisible()

  await composer.fill("a flaky one")
  await composer.press("Enter")
  await expect(thread.getByText("reported an error.")).toBeVisible()
  const retry = thread.getByRole("button", { name: "Try again" })
  await expect(retry).toHaveCount(1)
  await page.screenshot({ path: "test-results/4-failed.png" })
  await retry.click()
  await expect(thread.getByText("You said: a flaky one")).toBeVisible()
  await expect(retry).toHaveCount(0)
  await page.screenshot({ path: "test-results/5-tried-again.png" })
})

test("a Person signs in from the turn that needed it, and it goes again", async () => {
  window = await startWindow({ account: true })
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("needs you to sign in.")).toBeVisible()
  // A way in a terminal runs in one, or by hand: the Harness's own program.
  await expect(
    thread.getByRole("button", { name: "Sign in with Fake account" })
  ).toBeVisible()
  await expect(thread.getByText(/banda-fake-agent --sign-in$/)).toBeVisible()
  await page.screenshot({ path: "test-results/4-sign-in.png" })

  await thread
    .getByRole("button", { name: "Sign in with Fake browser" })
    .click()
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect(thread.getByText("needs you to sign in.")).toBeVisible()
  await expect(
    thread.getByRole("button", { name: "Sign in with Fake browser" })
  ).toHaveCount(0)
})

test("a Person signs in in a terminal below the turn, and it goes again", async () => {
  window = await startWindow({ account: true })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("needs you to sign in.")).toBeVisible()
  const signIn = thread.getByRole("button", {
    name: "Sign in with Fake account",
  })

  // A wrong code: the program ends with 1, and the turn waits.
  await signIn.click()
  const first = page.getByRole("region", { name: "Sign in: Fake account" })
  const firstScreen = first.getByRole("region", { name: "Terminal screen" })
  await expect(firstScreen).toHaveAttribute("data-state", "running")
  await firstScreen.click()
  await page.keyboard.type("wrong")
  await page.keyboard.press("Enter")
  await expect(first.getByText("The program ended with code 1.")).toBeVisible()
  await expect(thread.getByText("You said: hello")).toHaveCount(0)
  await cardTab(page, "Sign in: Fake account").click({ button: "middle" })

  // The right one, after a reload: the terminal Pane signs in, the turn
  // goes again, and the Pane closes.
  await signIn.click()
  const terminal = page.getByRole("region", { name: "Sign in: Fake account" })
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await page.screenshot({ path: "test-results/6-sign-in-terminal.png" })
  await page.reload()
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("fake-code")
  await page.keyboard.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect(terminal).toBeHidden()
})

test("a Person works in a terminal in the Project, and closing it stops the shell", async () => {
  window = await startWindow()
  const { page, dir } = window
  await terminalIn(window)

  const terminal = terminalTile(page)
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("echo $$ > shell.pid; printf 'é 😀' > typed.txt")
  await page.keyboard.press("Enter")
  const project = join(dir, "root", "Work")
  await expect.poll(() => read(join(project, "typed.txt"))).toBe("é 😀")
  await page.screenshot({ path: "test-results/7-terminal.png" })

  // Out of the card, as the Person goes to a New Task, and back from its
  // line: the same shell goes on.
  await page.keyboard.press("Alt+Enter")
  await expect(screen).toBeHidden()
  await sidebarOf(page)
    .getByRole("option", { name: /root\/Work/ })
    .click()
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("echo again >> typed.txt")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "typed.txt"))).toBe("é 😀again\n")

  // Ctrl+W is the shell's: it deletes a word. Alt+W closes the Pane.
  await page.keyboard.type("echo one > word.txt two")
  await page.keyboard.press("Control+w")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "word.txt"))).toBe("one\n")

  // Ctrl added to a key Banda takes hands the shell that key with Alt:
  // Ctrl+Alt+W is Alt+W, Escape and w. A key Banda leaves free is sent as
  // it was: Ctrl+Alt+B is Escape and Ctrl+B.
  // The keys wait for read: the shell drops what was typed ahead.
  await page.keyboard.type(
    `: > reading; IFS= read -r x; printf '%s' "$x" > alt.txt`
  )
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "reading"))).toBe("")
  await page.keyboard.press("Control+Alt+KeyW")
  await page.keyboard.press("Control+Alt+KeyB")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(project, "alt.txt"))).toBe("\x1bw\x1b\x02")
  await expect(terminal).toBeVisible()

  // Its header says what runs in it, and where.
  const header = terminal.locator("header")
  await expect(header).toContainText("root/Work")
  await page.keyboard.type("cat")
  await page.keyboard.press("Enter")
  await expect(header.getByRole("heading")).toHaveText("cat")

  const shell = Number(read(join(project, "shell.pid")))
  await page.keyboard.press("Alt+KeyW")
  // What still runs in it is said first.
  await expect(page.getByText("cat still runs. Closing ends it.")).toBeVisible()
  await page.keyboard.press("Enter")
  await expect(terminal).toBeHidden()
  await expect.poll(() => running(shell)).toBe(false)
})

test("with Ctrl+Alt the mod, Banda's keys hold it and Alt keys are the shell's (ADR 0068)", async () => {
  window = await startWindow({
    files: { "config/keys.toml": 'mod = "Ctrl+Alt"\n' },
  })
  const { page, dir } = window
  await addWork(window)
  await page.keyboard.press("Control+Alt+KeyN")
  await offered(page.locator("section[data-tile]"), "Terminal").click()
  const terminal = terminalTile(page)
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()

  // Alt+R is the shell's now, Escape and r, as the program asked for it.
  const space = join(dir, "root", "Work")
  await page.keyboard.type(
    `: > reading; IFS= read -r x; printf '%s' "$x" > alt.txt`
  )
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(space, "reading"))).toBe("")
  await page.keyboard.press("Alt+KeyR")
  await page.keyboard.press("Enter")
  await expect.poll(() => read(join(space, "alt.txt"))).toBe("\x1br")

  // Ctrl+Alt+A hides the sidebar, and the Pane's close button names
  // Ctrl+Alt+W.
  await page.keyboard.press("Control+Alt+KeyA")
  await expect(sidebarOf(page)).toBeHidden()
  await expect(
    terminal.locator('header button[data-tip^="Close"]')
  ).toHaveAttribute("data-tip", "Close (Ctrl+Alt+W)")
})

test("a server started in a terminal shows on the bar, opens in a browser Pane and stops", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  await expect(page.getByRole("region", { name: "New Task" })).toBeVisible()
  await openNew(page, "Terminal")
  const screen = terminalTile(page).getByRole("region", {
    name: "Terminal screen",
  })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type(
    `node -e "require('http').createServer((q, s) => s.end('served')).listen(0, '127.0.0.1', function () { console.log(' port ' + this.address().port + ' ') })" > served.txt 2>&1`
  )
  await page.keyboard.press("Enter")
  const served = join(dir, "root", "Work", "served.txt")
  await expect.poll(() => read(served)).toMatch(/ port \d+ /)
  const port = read(served)!.match(/ port (\d+) /)![1]!

  // The bar says its port, and its list who started it.
  const bar = page.getByRole("banner")
  const widget = bar.getByRole("button", { name: `Servers: localhost:${port}` })
  await expect(widget).toHaveText(`:${port}`)
  await widget.click()
  const row = page.getByRole("menuitem", {
    name: new RegExp(`^localhost:${port}`),
  })
  await expect(row).toContainText("Terminal · node -e")
  await page.screenshot({ path: "test-results/26-servers.png" })
  await row.click()
  await expect(page.getByRole("textbox", { name: "Address" })).toHaveValue(
    new RegExp(`^localhost:${port}/?$`)
  )

  // Its square stops it, and the bar has nothing more to say.
  await widget.click()
  await row.hover()
  await row.getByRole("button", { name: `Stop localhost:${port}` }).click()
  await expect(widget).toBeHidden()
})

/** A terminal's tile: its title follows what runs in it. */
function terminalTile(page: Page): Locator {
  return page.locator("section[data-tile]").filter({
    has: page.getByRole("region", { name: "Terminal screen" }),
  })
}

function running(pid: number): boolean {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

test("a Person chooses the model and the mode under the message box", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  // A shield beside the send button names the mode, and the model picker
  // the model and its effort, once the Harness offered them (ADR 0031).
  const mode = (name: string) =>
    thread.getByRole("button", { name: `Mode: ${name}` })
  const model = (name: string) =>
    thread.getByRole("button", { name: `Model: ${name}` })

  // Where the fence does not hold, as here, a new Thread starts
  // Supervised (ADR 0083).
  await expect(mode("Supervised")).toBeVisible()
  // Before its Harness said its models, the picker goes by its name.
  await expect(model("Fake AI")).toBeVisible()
  await composer.fill("which settings")
  await composer.press("Enter")
  await expect(
    thread.getByText("Mode default, model fast, brief false")
  ).toBeVisible()

  // The Harness offered its options with its first turn: its menu of
  // models, the first three while none are starred, the effort's levels
  // and Fast mode (ADR 0114, decision 5).
  await model("Fast, Medium").click()
  const effort = page.getByRole("radiogroup", { name: "Effort" })
  await expect(effort.getByRole("radio", { checked: true })).toHaveText(
    "Medium"
  )
  await page.getByRole("option", { name: /^Smart/ }).click()
  await expect(model("Smart, Medium")).toBeVisible()
  await model("Smart, Medium").click()
  await effort.getByRole("radio", { name: "Max" }).click()
  await expect(model("Smart, Max")).toBeVisible()
  const fast = page.getByRole("switch", { name: /^Fast mode/ })
  await fast.click()
  await expect(fast).toHaveAttribute("aria-checked", "true")
  await expect(model("Smart, Max, Fast mode")).toBeVisible()
  await page.screenshot({ path: "test-results/6-effort.png" })
  await page.keyboard.press("Escape")

  // With its first turn the Agent said its own modes too, and the menu
  // is theirs, by its names and lines (ADR 0200): Supervised reads as its
  // Manual. Bypass permissions the Person chose runs so, fence or none;
  // what it means with the fence is said once under the modes, and Plan
  // is Banda's beside them.
  await mode("Manual").click()
  await expect(page.getByRole("menuitemradio")).toHaveText([
    "ManualAlways ask before making changes",
    "Accept editsAutomatically accept all file edits",
    "AutoClaude handles permission decisions",
    "Bypass permissionsAccepts all permissions",
  ])
  await expect(
    page.getByRole("menuitem", {
      name: /^In Bypass permissions, this Agent is you, in Banda too\. No fence/,
    })
  ).toBeVisible()
  await expect(
    page.getByRole("menuitemcheckbox", { name: /^Plan/ })
  ).toHaveAttribute("aria-checked", "false")
  await page.getByRole("menuitemradio", { name: /Bypass permissions/ }).click()
  await mode("Bypass permissions").click()
  const brief = page.getByRole("menuitemcheckbox", { name: "Brief" })
  await brief.click()
  await expect(brief).toHaveAttribute("aria-checked", "true")
  await page.screenshot({ path: "test-results/6-modes.png" })
  await page.keyboard.press("Escape")
  await composer.fill("which settings now")
  await composer.press("Enter")
  await expect(
    thread.getByText("Mode bypassPermissions, model smart, brief true")
  ).toBeVisible()
  await composer.fill("which effort")
  await composer.press("Enter")
  await expect(thread.getByText("Effort max, fast true")).toBeVisible()

  // Plan shows only while it is on.
  const planMode = thread.getByRole("button", { name: "Plan", exact: true })
  await expect(planMode).toBeHidden()
  await composer.press("Shift+Tab")
  await expect(planMode).toBeVisible()
  await composer.fill("which settings in a plan")
  await composer.press("Enter")
  // A reply in plan mode is the plan.
  await expect(
    thread.getByRole("group", { name: "Proposed plan" })
  ).toContainText("Mode plan, model smart, brief true")
  await composer.fill("plan done")
  await composer.press("Enter")
  await expect(thread.getByText("The plan is ready.")).toBeVisible()
  await expect(mode("Accept edits")).toBeVisible()
  await expect(planMode).toBeHidden()
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/7-after-the-plan.png" })
})

/** The settings Pane in `page`, and its Fence row. */
const fenceRow = (page: Page) =>
  page
    .getByRole("region", { name: "Settings", exact: true })
    .locator('[data-key="fence"]')

test("where the fence does not hold, Full access says the Agent is you, and Learn more leads to why (ADR 0083)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread } = await draftTask(window)
  await thread.getByRole("button", { name: "Mode: Supervised" }).click()
  await expect(
    page.getByRole("menuitemradio", { name: /^Supervised/ })
  ).toHaveAttribute("aria-checked", "true")
  await expect(
    page.getByRole("menuitemradio", { name: /Full access/ })
  ).toContainText("Never asks. This Agent is you, in Banda too.")
  // Under the modes, the one reason, which leads to the Fence row.
  const why = page.getByRole("menuitem", {
    name: /off until it is designed whole/,
  })
  await expect(why).toHaveText(
    "No fence: off until it is designed whole (BANDA_FENCE=on turns it on). Learn more"
  )
  await page.screenshot({ path: "test-results/fence-missing-menu.png" })
  await why.click()
  const row = fenceRow(page)
  await expect(row).toBeVisible()
  await expect(row).toContainText(
    "Off. It is off until it is designed whole (BANDA_FENCE=on turns it on). New Tasks start Auto, unless you set another mode for them."
  )
  await expect(row).toContainText("In Full access, an Agent is you")
  // What an Agent gets behind the fence is for where it holds.
  await expect(row.getByRole("list", { name: "An Agent gets" })).toHaveCount(0)
})

test("where the fence holds whole, a new Thread starts Full access, with the Person's rights and not Banda's (ADR 0083)", async () => {
  window = await startWindow({ env: { BANDA_FENCE: "on" } })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const { fence } = JSON.parse(window.banda("status")) as {
    fence?: {
      fence: string
      layers?: string[]
      docker_group?: boolean
      movable?: string[]
    }
  }
  test.skip(
    fence?.fence !== "holds" ||
      !fence.layers?.includes("landlock") ||
      fence.docker_group === true ||
      (fence.movable?.length ?? 0) > 0,
    `the fence does not hold whole here: ${JSON.stringify(fence)}`
  )
  await thread.getByRole("button", { name: "Mode: Full access" }).click()
  await expect(
    page.getByRole("menuitemradio", { name: /Full access/ })
  ).toContainText("Never asks, and works with your rights, not Banda's.")
  await expect(page.getByRole("menuitem")).toHaveCount(0)
  await page.screenshot({ path: "test-results/fence-holds-menu.png" })
  await page.keyboard.press("Escape")
  await composer.fill("which settings")
  await composer.press("Enter")
  await expect(
    thread.getByText("Mode bypassPermissions, model fast, brief false")
  ).toBeVisible()

  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "General")
  const row = fenceRow(page)
  await expect(row).toContainText(
    "New Tasks start Full access, unless you set another mode for them."
  )
  await expect(row.getByRole("list", { name: "It never gets" })).toContainText(
    "Banda's own data and keys"
  )

  // Its Project is trusted, as nothing marked it foreign: its Agents get
  // the GitHub token and the ssh-agent only once the Person says they
  // trust it.
  await toSection(settings, "Projects")
  const trust = settings.locator('[data-key="trust"]')
  await expect(trust).toContainText(
    "Its Agents get your GitHub token and ssh-agent once you say you trust it."
  )
  await trust.getByRole("button", { name: "Say you trust it…" }).click()
  const saying = page.getByRole("dialog", {
    name: "Give Work's Agents your GitHub token and ssh-agent?",
  })
  await expect(saying).toContainText(
    "Say you trust it, and its Agents get your GitHub token and ssh-agent from their next turn."
  )
  await page.screenshot({ path: "test-results/fence-trust-said.png" })
  await saying.getByRole("button", { name: "Trust", exact: true }).click()
  await expect(trust).toContainText(
    "Its Agents also get your GitHub token and ssh-agent."
  )
  await expect(
    trust.getByRole("button", { name: "Say you trust it…" })
  ).toHaveCount(0)
  await expect(
    trust.getByRole("button", { name: "Stop trusting" })
  ).toBeVisible()
})

test("Threads Banda keeps Supervised: one notice on the machine for those from before the fence, a line in one whose Full access was chosen (ADR 0083)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const toastIn = (region: string) =>
    page
      .getByRole("region", { name: region, exact: true })
      .locator("[data-sonner-toast]")
      .filter({ hasText: "Tasks in Full access now run Supervised" })
  const notice = toastIn("Notifications")
  const line = thread
    .getByRole("group", { name: "Mode" })
    .filter({ hasText: "Started Supervised" })
  let asked = 0
  /** The window drawn again, as soon after its start as the test goes:
   * not a start that broke (ADR 0039). */
  const reload = async () => {
    await page.evaluate(() => localStorage.removeItem("banda.starts"))
    await page.reload()
  }
  /** Full access as the Person picks it, by the Agent's own name for it
   * once its first turn said them (ADR 0200), then marked as `mark`, and
   * a turn: it runs Supervised, the Agent's Manual. */
  const kept = async (mark: "fenced" | null) => {
    await thread.getByRole("button", { name: /^Mode: / }).click()
    await page
      .getByRole("menuitemradio", { name: /Bypass permissions/ })
      .click()
    await expect(
      thread.getByRole("button", { name: "Mode: Bypass permissions" })
    ).toBeVisible()
    markFullAccess(dir, mark)
    asked += 1
    await composer.fill(`which settings ${asked}`)
    await composer.press("Enter")
    await expect(
      thread.getByText("Mode default, model fast, brief false")
    ).toHaveCount(asked)
    await expect(
      thread.getByRole("button", { name: "Mode: Manual" })
    ).toBeVisible()
  }

  // The Thread is made by its first message; Full access chosen in it
  // later is marked as the fence stands then.
  await composer.fill("start")
  await composer.press("Enter")
  await expect(thread.getByText("You said: start")).toBeVisible()

  // Full access from before the fence was nobody's choice: one notice,
  // which the notifications module tells, says Threads now start
  // Supervised, and leads to why.
  await kept(null)
  await expect(notice).toContainText(
    "No fence: off until it is designed whole (BANDA_FENCE=on turns it on)."
  )
  await expect(line).toHaveCount(0)
  await page.screenshot({ path: "test-results/fence-notice.png" })
  // The bell shows it again, with its Learn more (ADR 0048, #4436).
  await page
    .getByRole("banner")
    .getByRole("button", { name: "Notifications" })
    .click()
  const again = page.getByRole("region", { name: "The last notifications" })
  await expect(again).toContainText(
    "No fence: off until it is designed whole (BANDA_FENCE=on turns it on)."
  )
  await expect(notice).toHaveCount(0)
  await again.getByRole("button", { name: "Learn more", exact: true }).click()
  await expect(fenceRow(page)).toBeVisible()
  await expect(again).toHaveCount(0)
  // Settings come as a Sheet over the Thread: Esc takes it away, and the
  // keys go back to the Thread's composer, where they were (ADR 0110,
  // step 3).
  await page.keyboard.press("Escape")
  await expect(fenceRow(page)).toHaveCount(0)
  await expect(
    page
      .locator("section[data-tile][data-focused=true]")
      .getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeFocused()
  // Once on this machine, not once a Thread: a turn kept so again says
  // nothing, in the time a notice would take to show; nor as the window
  // opens again.
  // A toast lasts longer than the wait, so it is counted once, not
  // waited for to go.
  await kept(null)
  await page.waitForTimeout(1000)
  expect(await notice.count()).toBe(0)
  await reload()
  await expect(thread.getByText(/^Mode default/)).toHaveCount(asked)
  await kept(null)
  await page.waitForTimeout(1000)
  expect(await notice.count()).toBe(0)

  // Full access chosen where the fence held: the Thread says so itself,
  // until its next turn ends.
  await kept("fenced")
  await expect(line).toContainText(
    "Started SupervisedNo fence: off until it is designed whole (BANDA_FENCE=on turns it on)."
  )
  await page.screenshot({ path: "test-results/fence-line.png" })
  await reload()
  await expect(line).toBeVisible()
  await composer.fill("next")
  await composer.press("Enter")
  await expect(thread.getByText("You said: next")).toBeVisible()
  await expect(line).toHaveCount(0)
  await reload()
  await expect(thread.getByText("You said: next")).toBeVisible()
  await expect(line).toHaveCount(0)
  // Or until Dismiss, which a reload keeps.
  await kept("fenced")
  await line.getByRole("button", { name: "Dismiss" }).click()
  await expect(line).toHaveCount(0)
  await reload()
  await expect(thread.getByText(/^Mode default/)).toHaveCount(asked)
  await expect(line).toHaveCount(0)
  await expect(notice).toHaveCount(0)
})

test("All models stars a model into the menu, through the machine's agents.toml (ADR 0114, decision 6)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const model = thread.getByRole("button", { name: /^Model:/ })
  await model.click()
  await page.getByRole("button", { name: /^All models/ }).click()
  // A window over the Pane: the menu's models, then the rest.
  const all = page.getByRole("dialog", { name: "Models" })
  await expect(all.getByRole("group", { name: "In the menu" })).toBeVisible()
  await all.getByRole("button", { name: "Take Smart out of the menu" }).click()
  await expect(
    all
      .getByRole("group", { name: /^All of/ })
      .getByRole("option", { name: /^Smart/ })
  ).toBeVisible()
  await expect
    .poll(() => readFileSync(join(dir, "config/agents.toml"), "utf8"))
    .toMatch(/^fake = \["fast"\]$/m)
  await page.screenshot({ path: "test-results/6-all-models.png" })
  // Arrows and Enter choose; the window closes.
  await page.keyboard.press("ArrowDown")
  await page.keyboard.press("Enter")
  await expect(all).toBeHidden()
  await expect(model).toHaveAccessibleName(/^Model: Smart/)
  // The Thread's model stands first in the menu while it is not starred.
  await model.click()
  await expect(
    page.getByRole("listbox", { name: "Model" }).getByRole("option")
  ).toHaveText([/^Smart/, /^Fast/])
  await page.keyboard.press("Escape")
  // Esc closes the window too.
  await model.click()
  await page.getByRole("button", { name: /^All models/ }).click()
  await page.keyboard.press("Escape")
  await expect(all).toBeHidden()
})

test("a new Thread's account is chosen in its phrase, and its model in the Message box (ADR 0114)", async () => {
  window = await startWindow({ other: true })
  const { page } = window
  await draftTask(window)
  // The tile, by its title: the box is named for the Harness it writes to.
  const thread = page.getByRole("region", { name: "New Task" })
  // "Write to [who] in [where]": who lists each Harness's accounts.
  await thread.getByRole("button", { name: "Account: Fake AI" }).click()
  await page.getByRole("button", { name: /^Other AI/ }).click()
  const toOther = thread.getByRole("textbox", { name: "Message to Other AI" })
  await expect(toOther).toBeVisible()
  await toOther.fill("hello")
  await toOther.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()

  // Once a Thread ran on it, a Harness's models are in the Message box.
  await page.keyboard.press("Alt+Enter")
  const next = page.getByRole("region", { name: "New Task" })
  await next.getByRole("button", { name: "Account: Fake AI" }).click()
  await page.getByRole("button", { name: /^Other AI/ }).click()
  await next.getByRole("button", { name: /^Model: Fast/ }).click()
  const models = page.getByRole("listbox", { name: "Model" })
  await expect(models.getByRole("option")).toHaveText([/^Fast/, /^Smart/])
  await page.screenshot({ path: "test-results/6-every-harness.png" })
  await models.getByRole("option", { name: "Smart" }).click()
  await expect(
    next.getByRole("button", { name: "Model: Smart, Medium" })
  ).toBeVisible()
  const message = next.getByRole("textbox", { name: "Message to Other AI" })
  await message.fill("which settings")
  await message.press("Enter")
  await expect(page.getByText(/Mode default, model smart/)).toBeVisible()
})

test("a Person fills in the form an Agent asks with", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("choose a colour")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Which colour?" })
  await expect(question.getByText("Like the sea")).toBeVisible()
  // The question's own words are the last of its choices, not a page.
  await expect(question.getByLabel("In your own words")).toBeVisible()
  await expect(question.getByRole("button", { name: "Next" })).toHaveCount(0)
  await page.screenshot({ path: "test-results/8-form.png" })
  // One question of one choice: its pick answers it.
  await question.getByRole("radio", { name: /^Blue/ }).click()
  await expect(thread.getByText("You chose Blue.")).toBeVisible()
  await expect(question).toBeHidden()
  // Answered, it is its line, the choices opening from it, the one taken
  // marked (#3439).
  const lines = (said: string) =>
    thread.locator("[data-answered]", { hasText: "Which colour?" }).filter({
      hasText: said,
    })
  await lines("Blue").getByRole("button").click()
  await expect(lines("Blue").getByText("taken")).toBeVisible()
  // Closed again, it names no other choice.
  await lines("Blue").getByRole("button").click()

  await composer.fill("choose once more")
  await composer.press("Enter")
  const again = thread.getByRole("group", { name: "Which colour?" }).last()
  // The key after the choices goes to the own words, and Enter sends them.
  await again.getByRole("radio", { name: /^Red/ }).focus()
  await page.keyboard.press("3")
  await expect(again.getByLabel("In your own words")).toBeFocused()
  await page.keyboard.type("Green")
  await page.keyboard.press("Enter")
  await expect(thread.getByText("You chose Green.")).toBeVisible()

  await composer.fill("choose with drinks")
  await composer.press("Enter")
  const both = thread.getByRole("group", { name: "Which colour?" }).last()
  const steps = both.getByRole("navigation", { name: "Questions" })
  await expect(steps.getByRole("button")).toHaveText(["1Colour", "2Drinks"])
  // A pick moves on to the next question, and its step is ticked.
  await both.getByRole("radio", { name: /^Red/ }).focus()
  await page.keyboard.press("2")
  await expect(both.getByText("What to drink?")).toBeVisible()
  await expect(steps.getByRole("button", { name: /Colour/ })).toContainText(
    "Colour"
  )
  await both.getByRole("checkbox", { name: "Tea" }).click()
  await both.getByLabel("In your own words").last().fill("Milk")
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/9-questions.png" })
  await both.getByRole("button", { name: "Submit" }).click()
  await expect(
    thread.getByText("You chose Blue. To drink: Tea, Milk.")
  ).toBeVisible()
  await page.screenshot({ path: "test-results/9-answered.png" })

  // What it showed before it asked, and the answer, stay in sight once
  // the turn's work folds (#2361).
  await composer.fill("choose shown")
  await composer.press("Enter")
  const shown = thread.getByRole("group", { name: "Which colour?" }).last()
  await expect(thread.getByText("Two colours:")).toBeVisible()
  await shown.getByRole("radio", { name: /^Red/ }).click()
  await expect(thread.getByText("You chose Red.")).toBeVisible()
  await expect(
    thread.getByRole("button", { name: /^Worked for/ })
  ).toBeVisible()
  await expect(thread.getByText("Two colours:")).toBeVisible()
  await expect(lines("Red")).toBeVisible()

  // What it asks reads as a reply does: code is code, and a file's path
  // a link, in a choice's words too (#2361).
  await composer.fill("choose marked")
  await composer.press("Enter")
  const marked = thread.getByRole("group", { name: "Which colour?" }).last()
  await expect(marked.locator("code", { hasText: "--sea" })).toBeVisible()
  await expect(marked.getByRole("link", { name: /sea\.css/ })).toBeVisible()
  await page.screenshot({ path: "test-results/9-marked.png" })
  await marked.getByRole("radio", { name: /^Red/ }).click()
  await expect(lines("Red")).toHaveCount(2)

  // A choice that says what it looks like shows it beside the choices:
  // a pick is a look, and Submit chooses (#2361).
  await composer.fill("choose previews")
  await composer.press("Enter")
  const previews = thread.getByRole("group", { name: "Which colour?" }).last()
  const red = previews.getByRole("region", { name: "Preview of Red" })
  await expect(red.getByRole("img", { name: "Red" })).toBeVisible()
  await previews.getByRole("radio", { name: /^Blue/ }).click()
  const blue = previews.getByRole("region", { name: "Preview of Blue" })
  await expect(blue.getByRole("table")).toBeVisible()
  await expect(blue.locator("code", { hasText: "--sea" })).toBeVisible()
  await page.screenshot({ path: "test-results/9-previews.png" })
  const chose = thread.getByText("You chose Blue.", { exact: true })
  await expect(chose).toHaveCount(1)
  await previews.getByRole("button", { name: "Submit" }).click()
  await expect(chose).toHaveCount(2)
  // Answered, the line opens what was chosen, as it looked.
  await lines("Blue").last().getByRole("button").click()
  await expect(
    thread.getByRole("region", { name: "Preview of Blue" }).getByRole("table")
  ).toBeVisible()
})

/** A Thread with a turn done, and plan mode on: Shift+Tab switches it, as
 * in T3 Code. */
async function planning() {
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const planMode = thread.getByRole("button", { name: "Plan", exact: true })
  await composer.press("Shift+Tab")
  await expect(planMode).toBeVisible()
  return { thread, composer, planMode }
}

test("a plan waits for the Person to implement it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer, planMode } = await planning()
  await composer.fill("a plan for the notes")
  await composer.press("Enter")
  const proposed = thread.getByRole("group", { name: "Proposed plan" })
  await expect(proposed).toContainText("You said: a plan for the notes")
  const ready = thread.getByRole("group", { name: "Plan ready" })
  await expect(ready).toContainText("You said: a plan for the notes")
  await expect(composer).toHaveAttribute("aria-placeholder", /refine the plan/)
  await page.screenshot({ path: "test-results/7b-plan-ready.png" })

  await ready.getByRole("button", { name: "Implement" }).click()
  await expect(thread.getByText("You said: Implement the plan.")).toBeVisible()
  await expect(planMode).toBeHidden()
  await expect(ready).toBeHidden()
})

test("a proposed plan opens its table as a Pane like a reply (#4915)", async () => {
  window = await startWindow()
  const { thread, composer } = await planning()
  await composer.fill("Places to visit\n\n| City |\n| --- |\n| Porto |")
  await composer.press("Enter")
  const plan = thread.getByRole("group", { name: "Proposed plan" })
  await expect(plan.getByRole("cell", { name: "Porto" })).toBeVisible()
  await plan.getByRole("button", { name: "Open as Pane" }).click()
  await expect(cardTab(window.page, "Table")).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await expect(
    window.page
      .getByRole("table", { name: "table.csv" })
      .getByRole("cell", { name: "Porto" })
  ).toBeVisible()
})

test("a plan Claude Code asks to carry out shows in its card, answered on the composer", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer, planMode } = await planning()

  // The fake agent asks to leave plan mode with its plan, as Claude Code
  // does: the plan is the card, its answers on the composer.
  await composer.fill("propose")
  await composer.press("Enter")
  const proposed = thread.getByRole("group", { name: "Proposed plan" })
  await expect(
    proposed.getByRole("heading", { name: "Tidy the notes" })
  ).toBeVisible()
  await expect(proposed).toContainText("Sort them.")
  await page.screenshot({ path: "test-results/7c-plan-asked.png" })
  await thread
    .getByRole("group", { name: "Approve Plan" })
    .getByRole("button", { name: "Yes, manually approve edits" })
    .click()
  await expect(thread.getByText("The notes are tidy.")).toBeVisible()
  await expect(proposed.locator("[data-answered=chose]")).toContainText(
    "Yes, manually approve edits"
  )
  // The Thread follows the Harness out of plan mode; nothing waits.
  await expect(planMode).toBeHidden()
  await expect(thread.getByRole("group", { name: "Plan ready" })).toBeHidden()
  await expect(
    thread.getByRole("group", { name: "Proposed plan" })
  ).toHaveCount(1)
})

test("a message sent while the Agent asks says no to it", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)

  await composer.fill("please ask first")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Run a check" })
  // The answer the Harness keeps for next time waits under More.
  await expect(question.getByRole("button", { name: "More" })).toBeVisible()
  await expect(composer).toHaveAttribute(
    "aria-placeholder",
    /^Answer above, or write to say no/
  )
  await composer.fill("something else instead")
  await composer.press("Enter")
  await expect(
    thread.getByText("You said: something else instead")
  ).toBeVisible()
  await openWork(thread)
  await expect(thread.getByText("I did not run the check.")).toBeVisible()
})

test("a Question's keys answer it from the composer: Esc says no, Enter allows", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)

  await composer.fill("please ask first")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Run a check" })
  await expect(question).toBeVisible()
  await composer.press("Escape")
  await expect(question).toBeHidden()
  await openWork(thread)
  await expect(
    thread.locator("[data-answered=declined]", { hasText: "Run a check" })
  ).toBeVisible()

  // Asked again, Enter in the empty composer gives the main answer.
  await composer.fill("please ask first")
  await composer.press("Enter")
  await expect(question).toBeVisible()
  await composer.press("Enter")
  await expect(thread.getByText("The check passed.")).toBeVisible()
  await expect(question).toBeHidden()
})

test("a tool call opens on what it changed and what it printed", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("edit the notes")
  await composer.press("Enter")
  await expect(thread.getByText("I edited notes.md.")).toBeVisible()
  await openWork(thread)
  // In the past tense once done (ADR 0058, decision 4).
  const edit = thread.getByRole("button", { name: /Edited notes\.md/ })
  await expect(edit).toHaveText(/\+2\s*−1/)
  await edit.click()
  const change = thread.locator("[data-slot=diff]")
  await expect(change).toBeVisible()
  await expect(change.locator("[data-kind=removed]")).toHaveText("−two")
  await expect(change.locator("[data-kind=added]")).toHaveText(["+2", "+four"])

  // Changes opens the turn's Diff beside the Thread, at that file.
  const changed = thread.getByRole("region", { name: "Changed files" })
  // A card with a verb (ADR 0058, decision 7).
  await expect(changed).toContainText("Edited 1 file")
  await changed.getByRole("button", { name: /Changes in .*notes\.md/ }).click()
  const card = nextCard(page)
  const diff = card.getByRole("region", { name: "Diff" })
  await expect(thread).toBeInViewport()
  await expect(card.locator("[data-carries]")).toHaveCount(1)
  const scope = diff.getByRole("button", { name: "Scope" })
  await expect(scope).toHaveText("edit the notes")
  await expect(diff.getByText("two", { exact: true })).toBeVisible()
  await page.screenshot({ path: "test-results/10-diff-pane.png" })
  // Its menu offers the Thread's turns that changed files.
  await scope.click()
  await page.getByRole("menuitem", { name: "Turns" }).hover()
  await expect(
    page.getByRole("menuitem", { name: /edit the notes/ })
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await page.keyboard.press("Escape")
  await cardTab(page, "Diff").click({ button: "middle" })

  await composer.fill("run the tests")
  await composer.press("Enter")
  await expect(thread.getByText("The tests passed.")).toBeVisible()
  await openWork(thread)
  await thread.getByRole("button", { name: /Ran the tests/ }).click()
  const printed = thread.locator("[data-slot=console]")
  await expect(printed).toBeVisible()
  await expect(printed).toContainText("test two ... ok")
  // The fold opened above the reply; the console's own end is in view.
  await printed.scrollIntoViewIfNeeded()
  await expect(printed.getByText("Finished.")).toBeInViewport({ ratio: 1 })
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/10-tool-calls.png" })
})

test("an Agent's plan shows its steps, and the context how full it is", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("work in steps")
  await composer.press("Enter")
  await expect(thread.getByText("All three steps are done.")).toBeVisible()
  const plan = thread.getByRole("region", { name: "Steps" })
  await expect(plan.getByText("3 of 3", { exact: true })).toBeVisible()
  await expect(plan.getByRole("listitem")).toHaveText([
    /Read the notes/,
    /Fix the typo/,
    /Check the result/,
  ])
  // How full the context is shows from half full (ADR 0031).
  const meter = thread.getByRole("meter", { name: "Context used" })
  await expect(meter).toBeHidden()
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/11-plan.png" })
  await composer.fill("later")
  await composer.press("Enter")
  await expect(meter).toHaveAttribute("aria-valuetext", /^75% of the context/)
})

test("a message starts with a slash command its Agent offers", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const commands = thread.getByRole("listbox", { name: "Slash commands" })

  // Its Harness says its slash commands once its session opens.
  await composer.fill("/")
  await expect(
    thread.getByText("No slash commands from Fake AI yet.")
  ).toHaveAttribute("role", "status")
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  await composer.fill("/re")
  await expect(commands.getByRole("option")).toHaveText([
    /^\/review/,
    /^\/plan/,
  ])
  await expect(composer).toHaveAttribute(
    "aria-activedescendant",
    (await commands.getByRole("option").first().getAttribute("id"))!
  )
  await page.screenshot({ path: "test-results/12-commands.png" })
  await composer.press("Enter")
  // Picked, it is a chip, as a file is, and goes as its words.
  const command = composer.locator('[data-chip="command"]')
  await expect(command).toHaveText("review")
  await expect(command).toHaveAttribute("title", "review")
  await expect(commands).toBeHidden()
  await composer.pressSequentially("the notes")
  await composer.press("Enter")
  await expect(thread.getByText("You said: /review the notes")).toBeVisible()
  // Sent, its bubble shows the chip the box did.
  await expect(
    thread.locator('[data-slot=prompt-view] [data-chip="command"]')
  ).toHaveText("review")

  // A slip is dotted under once the caret leaves it, and says which.
  await composer.fill("/reveiw it")
  const slip = composer.locator("[title*='is not a command here']")
  await expect(slip).toHaveText("/reveiw")
  await expect(slip).toHaveAttribute("title", /Like \/review\?$/)
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")

  // The window's own switch plan mode and send nothing.
  await composer.fill("/pl")
  await commands.getByRole("option", { name: /^\/plan/ }).click()
  await expect(composer).toHaveText("")
  await expect(
    thread.getByRole("button", { name: "Plan", exact: true })
  ).toBeVisible()
  await expect(composer).toBeFocused()

  await composer.fill("/default")
  await expect(commands).toBeVisible()
  await composer.press("Escape")
  await expect(commands).toBeHidden()
  await composer.press("Enter")
  await expect(composer).toHaveText("")
  await expect(
    thread.getByRole("button", { name: "Plan", exact: true })
  ).toBeHidden()
  await expect(thread.getByText("You said: /default")).toBeHidden()

  // A command starts any line, not only the message.
  await composer.pressSequentially("first")
  await composer.press("Shift+Enter")
  await composer.pressSequentially("/rev")
  await expect(commands).toBeVisible()
  await composer.press("Enter")
  // Not at the message's start, the Harness reads it as words: no chip.
  await expect(composer.locator("p")).toHaveText(["first", "/review"])
  await expect(composer.locator('[data-chip="command"]')).toHaveCount(0)
})

test("a message names a skill its Agent has with $, anywhere in it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const skills = thread.getByRole("listbox", { name: "Skills" })

  // Before its Harness says its skills, `$` is text, as in a price, and a
  // draft's name of one stays text.
  await composer.pressSequentially("costs $")
  await expect(skills).toBeHidden()
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect(composer).toHaveAttribute(
    "aria-placeholder",
    "Write to Fake AI. @ files, / commands, $ skills"
  )

  // Its skills are not slash commands.
  await composer.fill("/")
  await expect(
    thread.getByRole("listbox", { name: "Slash commands" }).getByRole("option")
  ).not.toContainText(["$explain"])

  await composer.fill("")
  await composer.pressSequentially("then $exp")
  await expect(skills.getByRole("option")).toHaveText([/^\$explain/])
  await expect(skills).toContainText("Explain the code it is pointed at")
  await page.screenshot({ path: "test-results/12-skills.png" })
  await composer.press("Enter")
  await expect(skills).toBeHidden()
  const chip = composer.locator('[data-chip="skill"]')
  await expect(chip).toHaveText("explain")
  await composer.pressSequentially("this")
  await composer.press("Enter")
  await expect(thread.getByText("You said: then $explain this")).toBeVisible()
  // Sent, its bubble shows the chip the box did.
  await expect(
    thread.locator('[data-slot=prompt-view] [data-chip="skill"]')
  ).toHaveText("explain")

  // A skill's name pasted is a chip, as a file's path is.
  await composer.evaluate((box) => {
    const data = new DataTransfer()
    data.setData("text/plain", "$explain again")
    const paste = { clipboardData: data, bubbles: true, cancelable: true }
    box.dispatchEvent(new ClipboardEvent("paste", paste))
  })
  await expect(chip).toHaveText("explain")
  await expect(composer).toHaveText("explain again")
})

test("a message carries images to its Agent", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const shot = resolve(import.meta.dirname, "shot.png")
  const files = thread.locator('input[type="file"]')

  // An image goes to the engine as it is added, and can be taken back.
  await files.setInputFiles(shot)
  const waiting = thread.getByRole("list", { name: "Images to send" })
  await expect(waiting.getByRole("img", { name: "shot.png" })).toBeVisible()
  await waiting.getByRole("button", { name: "Remove shot.png" }).click()
  await expect(waiting).toBeHidden()

  // Any other file is kept in the Project and named, as when dropped.
  await files.setInputFiles({
    name: "notes.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("notes"),
  })
  await expect(composer.locator("[data-chip=file]")).toContainText("notes.txt")

  await files.setInputFiles(shot)
  await expect(waiting.getByRole("img", { name: "shot.png" })).toBeVisible()
  await composer.fill("look")
  await page.screenshot({ path: "test-results/13-images-to-send.png" })
  await composer.press("Enter")
  await expect(thread.getByText("You said: look")).toBeVisible()
  await openWork(thread)
  await expect(thread.getByText("I see 1 image: image/png.")).toBeVisible()
  await expect(waiting).toBeHidden()
  const sent = thread.getByRole("button", { name: "Quick Look shot.png" })
  await expect(sent.getByRole("img", { name: "shot.png" })).toBeVisible()
  await page.screenshot({ path: "test-results/14-images.png" })

  // A press shows the image whole, in Quick Look (ADR 0193).
  await sent.click()
  const whole = page.getByRole("region", { name: "Quick Look: shot.png" })
  await expect(whole.getByRole("img")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(whole).toBeHidden()

  // An image added waits in the Thread's draft, as its text does, and
  // comes back with the window. It shows at once, and is the draft's once
  // the engine keeps it: from then on a press looks at it.
  await files.setInputFiles(shot)
  await expect(
    waiting.getByRole("button", { name: "Quick Look shot.png" })
  ).toBeVisible()
  await composer.fill("kept")
  await page.reload()
  await expect(composer).toHaveText("kept")
  await expect(waiting.getByRole("img", { name: "shot.png" })).toBeVisible()

  // An image alone is a message too.
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")
  await expect(composer).toHaveText("")
  await thread.getByRole("button", { name: "Send" }).click()
  await expect(
    thread.getByRole("button", { name: "Quick Look shot.png" })
  ).toHaveCount(2)

  // An image dropped anywhere on the Thread joins the message, and one
  // wider than 2000 pixels goes 2000 wide, as in T3 Code.
  const wide = await page.evaluateHandle(async () => {
    const canvas = new OffscreenCanvas(3000, 1000)
    const context = canvas.getContext("2d")!
    context.fillStyle = "#3b82f6"
    context.fillRect(0, 0, 3000, 1000)
    const blob = await canvas.convertToBlob({ type: "image/png" })
    const dragged = new DataTransfer()
    dragged.items.add(new File([blob], "wide.png", { type: "image/png" }))
    return dragged
  })
  const transcript = thread.getByRole("region", { name: "Task with Fake AI" })
  await transcript.dispatchEvent("dragover", { dataTransfer: wide })
  await transcript.dispatchEvent("drop", { dataTransfer: wide })
  await expect(waiting.getByRole("img", { name: "wide.png" })).toBeVisible()
  await waiting.getByRole("button", { name: "Quick Look wide.png" }).click()
  await expect(
    page.getByRole("region", { name: "Quick Look: wide.png" })
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await composer.fill("wide")
  await composer.press("Enter")
  await expect(thread.getByText("You said: wide")).toBeVisible()
  await thread.getByRole("button", { name: "Quick Look wide.png" }).click()
  const shown = page
    .getByRole("region", { name: "Quick Look: wide.png" })
    .getByRole("img")
  await expect
    .poll(() => shown.evaluate((img: HTMLImageElement) => img.naturalWidth))
    .toBe(2000)
})

test("a message goes into the turn that runs, or waits its turn in the queue", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const waits = thread.getByText("Waiting.")

  // While the Agent works, Enter sends a message into its turn.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(waits).toHaveCount(1)
  await composer.fill("also this")
  // The button steers too, and says so.
  await expect(thread.getByRole("button", { name: "Steer" })).toBeEnabled()
  await page.screenshot({ path: "test-results/15-steer.png" })
  await composer.press("Enter")
  await expect(thread.getByText("Steered: also this.")).toBeVisible()

  // Ctrl+Enter, or Ctrl+click on the button, has it wait for the turn to
  // end.
  await composer.fill("wait again")
  await composer.press("Enter")
  await expect(waits).toHaveCount(2)
  await composer.fill("second")
  await composer.press("Control+Enter")
  await composer.fill("third")
  await thread
    .getByRole("button", { name: "Steer" })
    .click({ modifiers: ["ControlOrMeta"] })
  const queue = thread.getByRole("list", { name: "Waiting messages" })
  await expect(queue.getByRole("listitem")).toHaveCount(2)
  await page.screenshot({ path: "test-results/16-queue.png" })

  const second = queue.getByRole("listitem").filter({ hasText: "second" })
  await second.getByRole("button", { name: "Edit" }).click()
  await second
    .getByRole("textbox", { name: "Waiting message" })
    .fill("second, changed")
  await second.getByRole("button", { name: "Save" }).click()
  await expect(second.getByText("second, changed")).toBeVisible()
  await queue
    .getByRole("listitem")
    .filter({ hasText: "third" })
    .getByRole("button", { name: "Remove" })
    .click()
  await expect(queue.getByRole("listitem")).toHaveCount(1)

  // A stop holds the queue until the Person continues.
  await thread.getByRole("button", { name: "Stop" }).click()
  await expect(
    thread.getByText("One message waits until you continue.")
  ).toBeVisible()
  await page.screenshot({ path: "test-results/17-held.png" })
  await thread.getByRole("button", { name: "Continue" }).click()
  await expect(thread.getByText("You said: second, changed")).toBeVisible()
  await expect(queue).toBeHidden()
  await expect(thread.getByText("third")).toBeHidden()

  // Send now puts a waiting message into the turn that runs.
  await composer.fill("wait once more")
  await composer.press("Enter")
  await expect(waits).toHaveCount(3)
  await composer.fill("now this")
  await composer.press("Control+Enter")
  await queue.getByRole("button", { name: "Send now" }).click()
  await expect(thread.getByText("Steered: now this.")).toBeVisible()
  await expect(queue).toBeHidden()
})

test("a Mac Control-click on Steer queues one message, an ordinary context menu sends nothing", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()

  // Chromium on macOS reports Control-click as a context menu. Exercise
  // that path even on a Linux runner, where Control-click is a click.
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "platform", { value: "MacIntel" })
  })
  await page.reload()
  await composer.fill("after this turn")
  const steer = thread.getByRole("button", { name: "Steer" })
  const queue = thread.getByRole("list", { name: "Waiting messages" })
  await steer.click({ button: "right" })
  await expect(composer).toHaveText("after this turn")
  await expect(queue).toBeHidden()
  await steer.click({ button: "right", modifiers: ["Control"] })
  await expect(queue.getByRole("listitem")).toHaveCount(1)
  await expect(queue).toContainText("after this turn")
  await expect(composer).toHaveText("")

  window.banda("settings", "set", "agents.toml", "enter", "queue")
  await composer.fill("right now")
  const enqueue = thread.getByRole("button", { name: "Queue", exact: true })
  await enqueue.click({ button: "right", modifiers: ["Control"] })
  await expect(thread.getByText("Steered: right now.")).toBeVisible()
})

test("Esc stops the turn that runs and keeps what is written, after a menu's Esc and never a Question's", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)
  const stopped = thread.getByText("Stopped.", { exact: true })
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()

  // An open menu takes the first Esc; the turn goes on.
  await composer.fill("/")
  const commands = thread.getByRole("listbox", { name: "Slash commands" })
  await expect(commands).toBeVisible()
  await composer.press("Escape")
  await expect(commands).toBeHidden()
  await expect(stopped).toBeHidden()

  // With a message written, Esc stops, and the message stays.
  await composer.fill("keep this")
  await composer.press("Escape")
  await expect(stopped).toBeVisible()
  await expect(composer).toHaveText("keep this")

  // While a Question waits, Esc says no to it and stops nothing.
  await composer.fill("ask")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Run a check" })
  await expect(question).toBeVisible()
  await composer.press("Escape")
  await expect(question).toBeHidden()
  await expect(stopped).toHaveCount(1)
})

test("the composer walks earlier messages, keeps a draft and edits what waits", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await composer.fill("again")
  await composer.press("Enter")
  await expect(thread.getByText("You said: again")).toBeVisible()

  // ↑ and ↓ in an empty box walk what the Person sent.
  await composer.press("ArrowUp")
  await expect(composer).toHaveText("again")
  await composer.press("ArrowUp")
  await expect(composer).toHaveText("hello")
  await composer.press("ArrowDown")
  await composer.press("ArrowDown")
  await expect(composer).toHaveText("")

  // Shift+Enter starts a line; ↑ on the second line moves the caret
  // first, and only then walks the history.
  await composer.pressSequentially("one")
  await composer.press("Shift+Enter")
  await composer.pressSequentially("two")
  await expect(composer.locator("p")).toHaveText(["one", "two"])
  await composer.press("ArrowUp")
  await expect(composer.locator("p")).toHaveText(["one", "two"])
  await composer.press("Enter")
  await expect(thread.getByText(/You said: one\s+two/)).toBeVisible()
  await expect(composer).toHaveText("")

  // Pasted text goes in as plain lines.
  await composer.evaluate((box) => {
    const data = new DataTransfer()
    data.setData("text/plain", "pasted\nlines")
    const paste = { clipboardData: data, bubbles: true, cancelable: true }
    box.dispatchEvent(new ClipboardEvent("paste", paste))
  })
  await expect(composer.locator("p")).toHaveText(["pasted", "lines"])
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")
  await expect(composer).toHaveText("")

  // What is written waits as the Thread's draft, until it is sent.
  const drafts = () =>
    page.evaluate(() =>
      Object.keys(localStorage)
        .filter((key) => key.startsWith("banda.agents.draft."))
        .map((key) => localStorage.getItem(key))
    )
  await composer.fill("half written")
  await expect.poll(drafts).toEqual(["half written"])
  // fill("") can leave the text, the editor's selection behind the page's.
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")
  await expect.poll(drafts).toEqual([])

  // ↑ opens the last message that waits, to change it, before the
  // earlier ones.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()
  await composer.fill("after it")
  await composer.press("Control+Enter")
  const queue = thread.getByRole("list", { name: "Waiting messages" })
  await expect(queue.getByText("after it")).toBeVisible()
  await expect(composer).toHaveText("")
  await composer.press("ArrowUp")
  const edit = thread.getByRole("textbox", { name: "Waiting message" })
  await expect(edit).toHaveValue("after it")
  await edit.fill("after it, changed")
  await edit.press("Enter")
  await expect(queue.getByText("after it, changed")).toBeVisible()
  await thread.getByRole("button", { name: "Stop" }).click()
})

test("a draft opens with the caret after it, in sight, and its last word opens no suggestions by itself (#3753)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const again = async () => {
    // Started over soon, as after a start that failed, it would ask.
    await page.evaluate(() => localStorage.removeItem("banda.starts"))
    await page.reload()
    await expect(composer).toHaveAttribute("aria-placeholder", /skills$/)
    await composer.focus()
  }

  await composer.fill("then $exp")
  await again()
  const skills = thread.getByRole("listbox", { name: "Skills" })
  await page.waitForTimeout(300)
  await expect(skills).toBeHidden()
  // Typed on, it is the word being typed again.
  await page.keyboard.type("l")
  await expect(composer).toHaveText("then $expl")
  await expect(skills.getByRole("option")).toHaveText([/^\$explain/])

  // After a rule, not in its place.
  await composer.fill("above\n---")
  await again()
  await expect(composer.locator("hr")).toHaveCount(1)
  await page.keyboard.type("below")
  await expect(composer.locator("hr")).toHaveCount(1)
  await expect(composer.locator("p").last()).toHaveText("below")

  const lines = Array.from({ length: 30 }, (_, i) => `line ${i}`)
  await composer.fill(lines.join("\n"))
  await again()
  await expect(composer.getByText("line 29")).toBeInViewport()
  await expect(
    composer.getByText("line 0", { exact: true })
  ).not.toBeInViewport()
})

/** How far below the top of `view` the top of `of` is, in px. */
const topIn = async (view: Locator, of: Locator) =>
  (await of.boundingBox())!.y - (await view.boundingBox())!.y

test("a sent message moves near the top, the end says what waits, and a Thread keeps its place", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  for (const word of ["one", "two", "three", "four", "five", "six"]) {
    await composer.fill(word)
    await composer.press("Enter")
    await expect(thread.getByText(`You said: ${word}`)).toBeVisible()
  }
  const log = thread.getByRole("log")
  const view = thread.getByRole("region", { name: "Task with Fake AI" })

  // The message sent sits near the top, its reply below it.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()
  const sent = log.getByText("wait here", { exact: true })
  await expect.poll(() => topIn(view, sent)).toBeLessThan(120)

  // Scrolled up, the button to the end says what waits there.
  for (const word of ["a", "b"]) {
    await composer.fill(word)
    await composer.press("Control+Enter")
    await expect(composer).toHaveText("")
  }
  await expect(
    thread.getByRole("list", { name: "Waiting messages" }).getByRole("listitem")
  ).toHaveCount(2)
  await log.hover()
  await page.mouse.wheel(0, -3000)
  const toEnd = thread.getByRole("button", { name: /^Scroll to end/ })
  await expect(toEnd).toHaveText("Scroll to end · 2 queued")
  await expect(toEnd).toHaveAttribute("data-active", "true")
  await page.screenshot({ path: "test-results/18b-scroll-to-end.png" })

  // Left for a New Task and opened again, it is where its Person left it.
  await expect(log.getByText("You said: one")).toBeInViewport()
  await page.keyboard.press("Alt+Enter")
  await expect(thread).toBeHidden()
  await page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /^one,/ })
    .click()
  await expect(thread.getByText("Waiting.")).toBeAttached()
  await expect(log.getByText("You said: one")).toBeInViewport()
  await expect(thread.getByText("Waiting.")).not.toBeInViewport()

  await toEnd.click()
  await expect(toEnd).toHaveAttribute("data-active", "false")
  await expect(thread.getByText("Waiting.")).toBeInViewport()
  await thread.getByRole("button", { name: "Stop" }).click()
})

test("scrolled up and back down by hand, the Thread's button to the end goes away", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const long = Array.from({ length: 30 }, (_, i) => `line ${i}`).join("\n\n")
  await composer.fill(long)
  await composer.press("Enter")
  await expect(thread.getByText("line 29").last()).toBeVisible()
  const view = thread.getByRole("region", { name: "Task with Fake AI" })
  const toEnd = thread.locator('[data-slot="message-scroller-button"]')
  await expect(toEnd).toHaveAttribute("data-active", "false")
  await view.hover()
  await page.mouse.wheel(0, -600)
  await expect(toEnd).toHaveAttribute("data-active", "true")
  // At the very end, though the last message's row reaches past it to
  // give its actions room.
  await page.mouse.wheel(0, 5000)
  await expect
    .poll(() =>
      view.evaluate((v) => v.scrollHeight - v.scrollTop - v.clientHeight)
    )
    .toBeLessThan(1)
  await expect(toEnd).toHaveAttribute("data-active", "false")
})

/** Sends `pages` in the Thread `composer` writes to: the Fake AI works on
 * until the function it returns is called, then replies with `count`
 * paragraphs, `page 0 of 30` on. */
async function pages(window: Window, composer: Locator, count = 30) {
  await composer.fill(`pages ${count}`)
  await composer.press("Enter")
  await expect(composer).toHaveText("")
  return () => writeFileSync(join(window.dir, "root", "Work", "go"), "")
}

test("back from another Task, a Task opens at the start of what came, and what fits does not jump", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const log = thread.getByRole("log")
  const view = thread.getByRole("region", { name: "Task with Fake AI" })
  for (const word of ["one", "two", "three"]) {
    await composer.fill(word)
    await composer.press("Enter")
    await expect(thread.getByText(`You said: ${word}`)).toBeVisible()
  }
  const title = await thread.getAttribute("aria-label")
  const leave = async () => {
    await page.keyboard.press("Alt+Enter")
    await expect(thread).toBeHidden()
    // The list holds still under the pointer.
    await leaveSidebar(page)
  }
  const back = async () => {
    await lineOf(page, title!).click()
    await expect(thread).toBeVisible()
    await leaveSidebar(page)
  }

  // A long reply that came while away opens at its start, near the top,
  // the line before it peeking; not at its end.
  const go = await pages(window, composer)
  await leave()
  go()
  // Away, it is out of reach: found by its words alone.
  await expect(page.getByText("page 29 of 30")).toBeAttached()
  await back()
  const start = log.getByText("page 0 of 30", { exact: true })
  await expect(start).toBeInViewport()
  // Near the top, under what the Person sent: its end peeking, where the
  // scroller had followed the reply while away; or whole, where the send
  // left it, as nothing moved since (#2845).
  await expect(log.getByText("pages 30", { exact: true })).toBeInViewport()
  await expect.poll(() => topIn(view, start)).toBeLessThan(150)
  await expect(log.getByText("page 29 of 30")).not.toBeInViewport()
  await page.screenshot({ path: "test-results/18b-back-from-away.png" })
  // Its button to the end takes the Person on.
  const toEnd = thread.locator('[data-slot="message-scroller-button"]')
  await expect(toEnd).toHaveAttribute("data-active", "true")
  await toEnd.click()
  await expect(toEnd).toHaveAttribute("data-active", "false")
  // There at once, though its start is still held on screen as it is drawn.
  await expect(log.getByText("page 29 of 30")).toBeInViewport()

  // A short one shows whole, below what was there: nothing jumps.
  const short = await pages(window, composer, 2)
  await leave()
  short()
  await expect(page.getByText("page 1 of 2")).toBeAttached()
  await back()
  await expect(log.getByText("page 1 of 2")).toBeInViewport()
  await expect(log.getByText("pages 2", { exact: true })).toBeInViewport()
})

test("opened again from the list, a Task left at its end opens at the start of what came", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const log = thread.getByRole("log")
  const view = thread.getByRole("region", { name: "Task with Fake AI" })
  await composer.fill("one")
  await composer.press("Enter")
  await expect(thread.getByText("You said: one")).toBeVisible()

  const go = await pages(window, composer)
  // Left at its end, for a New Task.
  await expect(log.getByText("pages 30", { exact: true })).toBeVisible()
  await page.keyboard.press("Alt+Enter")
  await expect(thread).toBeHidden()
  go()
  const row = page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /^one,/ })
  await expect(row.getByRole("img", { name: "Done" })).toBeVisible()
  await row.click()
  const start = log.getByText("page 0 of 30", { exact: true })
  await expect(start).toBeInViewport()
  await expect.poll(() => topIn(view, start)).toBeLessThan(160)
  await expect(log.getByText("page 29 of 30")).not.toBeInViewport()
})

test("Ctrl+F finds in the Thread and opens what folds it, and the minimap goes to a message", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("run it")
  await composer.press("Enter")
  await expect(thread.getByText("The tests passed.")).toBeVisible()
  for (const word of ["one", "two"]) {
    await composer.fill(word)
    await composer.press("Enter")
    await expect(thread.getByText(`You said: ${word}`)).toBeVisible()
  }
  const tool = thread.getByRole("button", { name: /Ran the tests/ })
  await expect(tool).toBeHidden()

  // Ctrl+F opens the find bar; what it finds in a folded turn shows.
  await composer.press("ControlOrMeta+f")
  const find = thread.getByRole("textbox", { name: "Find in thread" })
  await expect(find).toBeFocused()
  await find.fill("the tests")
  await expect(tool).toBeVisible()
  await expect(thread.getByText(/^1 of \d+$/)).toBeVisible()
  await find.press("Enter")
  await expect(thread.getByText(/^2 of \d+$/)).toBeVisible()
  await find.fill("nothing like it")
  await expect(thread.getByText("No results")).toBeVisible()
  // What the command printed is found too, and its call opens to show it.
  const printed = thread.getByText("test two ... ok")
  await expect(printed).toBeHidden()
  await find.fill("test two")
  await expect(printed).toBeVisible()
  await expect(thread.getByText("1 of 1")).toBeVisible()
  await find.fill("you said")
  await expect(printed).toBeHidden()
  await page.screenshot({ path: "test-results/18c-find.png" })
  await find.press("Escape")
  await expect(find).toBeHidden()
  await expect(tool).toBeHidden()

  // The minimap marks each message the Person sent, and goes to it.
  const minimap = thread.getByRole("navigation", { name: "Your messages" })
  await expect(minimap.getByRole("button")).toHaveCount(3)
  await minimap.getByRole("button", { name: "run it" }).click()
  await expect(
    thread.getByRole("log").getByText("run it", { exact: true })
  ).toBeInViewport()
})

test("Ctrl+↑ and ↓ go between the Person's messages and, past the last, to the Thread's end; in a draft they are the text's", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const long = Array.from({ length: 40 }, (_, at) => `Line ${at}.`).join("\n\n")
  for (const word of ["alpha", "beta", "gamma"]) {
    await composer.fill(`${word}\n\n${long}`)
    await composer.press("Enter")
    await expect(
      thread.locator("[data-quotable]").filter({ hasText: word })
    ).toHaveCount(1)
  }
  const view = thread.locator("[data-slot=message-scroller-viewport]")
  // How far under the view's top the message a Person sent stands.
  const topOf = (word: string) =>
    view.evaluate((view, word) => {
      const sent = [
        ...view.querySelectorAll<HTMLElement>("[data-message-id]"),
      ].find(
        (item) =>
          !item.querySelector("[data-quotable]") &&
          (item.textContent ?? "").trim().startsWith(word)
      )!
      return Math.round(
        sent.getBoundingClientRect().top - view.getBoundingClientRect().top
      )
    }, word)
  const atEnd = () =>
    view.evaluate(
      (view) => view.scrollHeight - view.clientHeight - view.scrollTop < 2
    )
  const near = (word: string) => expect.poll(() => topOf(word)).toBeLessThan(40)
  await expect.poll(atEnd).toBe(true)

  await composer.press("Control+ArrowUp")
  await near("gamma")
  await expect.poll(() => topOf("gamma")).toBeGreaterThanOrEqual(0)
  await composer.press("Control+ArrowUp")
  await near("beta")
  await composer.press("Control+ArrowDown")
  await near("gamma")
  await composer.press("Control+ArrowDown")
  await expect.poll(atEnd).toBe(true)

  // While a draft is written the keys are its own, and the Thread stays.
  await composer.fill("a draft")
  await composer.press("Control+ArrowUp")
  await page.waitForTimeout(300)
  expect(await atEnd()).toBe(true)
})

test("@ names a file in the Project's folder, picked from a list", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const project = join(dir, "root", "Work")
  mkdirSync(join(project, "src"), { recursive: true })
  writeFileSync(join(project, "src", "main.ts"), "")
  writeFileSync(join(project, "notes.md"), "")

  await composer.fill("look at @mai")
  const files = page.getByRole("listbox", { name: "Files" })
  await expect(files.getByRole("option")).toHaveCount(1)
  await expect(files.getByRole("option")).toContainText("main.ts")
  await expect(files.getByRole("option")).toContainText("src")
  await page.screenshot({ path: "test-results/18d-files.png" })
  await composer.press("Enter")
  // The file is a chip: its name, the path on hover.
  const chip = composer.locator("[data-chip=file]")
  await expect(chip).toHaveText("main.ts")
  await expect(chip).toHaveAttribute("title", "src/main.ts")
  await expect(files).toBeHidden()
  await page.screenshot({ path: "test-results/18e-file-chip.png" })
  // Backspace takes the space, then the chip whole.
  await composer.press("Backspace")
  await composer.press("Backspace")
  await expect(chip).toHaveCount(0)
  await expect(composer).toHaveText("look at")
  // Undo brings it back with what it pointed at, and redo takes it again.
  await composer.press("ControlOrMeta+z")
  await expect(chip).toHaveAttribute("title", "src/main.ts")
  await composer.press("ControlOrMeta+Shift+z")
  await expect(chip).toHaveCount(0)
  await expect(composer).toHaveText("look at")
  await composer.pressSequentially(" @mai")
  await expect(files.getByRole("option")).toHaveCount(1)
  await composer.press("Enter")
  await composer.pressSequentially("please")
  await composer.press("Enter")
  // It is sent as what it writes.
  await expect(
    thread.getByText("You said: look at @src/main.ts please")
  ).toBeVisible()

  // Nothing that holds the words says so.
  await composer.fill("@nothing-like-it")
  await expect(page.getByText("No file holds that.")).toBeVisible()
})

test("markdown is styled as it is typed, and sent as it was written", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  // A pair of delimiters styles what is between them as it closes.
  await composer.pressSequentially("make **this** bold, `npm i` code and ")
  await expect(composer.locator("strong")).toHaveText("this")
  await expect(composer.locator("code")).toHaveText("npm i")
  // Mod+B writes bold from here on, until it is pressed again; a name with
  // _ in it stays as it is.
  await composer.pressSequentially("snake_case_name ")
  await composer.press("ControlOrMeta+b")
  await composer.pressSequentially("this too")
  await composer.press("ControlOrMeta+b")
  await composer.pressSequentially("!")
  await expect(composer.locator("strong")).toHaveText(["this", "this too"])
  await page.screenshot({ path: "test-results/18f-markdown.png" })
  // It is sent as the markdown it was written as.
  await composer.press("Enter")
  await expect
    .poll(sent(thread, "snake_case_name"))
    .toBe("make **this** bold, `npm i` code and snake_case_name **this too**!")
  // Its bubble shows it as the box did.
  const bubble = thread.locator("[data-slot=bubble]")
  await expect(bubble.locator("strong")).toHaveText(["this", "this too"])

  // Walked back to, it is styled again.
  await composer.press("ArrowUp")
  await expect(composer.locator("strong")).toHaveText(["this", "this too"])
  await expect(composer.locator("code")).toHaveText("npm i")
})

test("a line's start makes it a heading, a list, a task, a quote or a rule", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const items = composer.locator("[data-item]")
  // At a Person's pace, each key held 20 ms, so they come that far apart:
  // keys sent back to back outrun the editor's news of the selection, and
  // a line's start reads text it has not heard of (issue #728).
  const typing = { delay: 20 }

  await composer.pressSequentially("# Plan", typing)
  await expect(composer.locator("h1")).toHaveText("Plan")
  // After a heading comes text; a list goes on with Shift+Enter, and an
  // empty item ends it, the line text again.
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("- one", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("two", typing)
  await expect(items).toHaveText(["•one", "•two"])
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  // Numbers go on; Tab takes an item in.
  await composer.pressSequentially("1. first", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("second", typing)
  await expect(items.nth(3)).toHaveText("2.second")
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  // A task's box ticks with a click.
  await composer.pressSequentially("- [ ] ship it", typing)
  const box = composer.getByRole("checkbox", { name: "To do" })
  await box.click()
  await expect(composer.getByRole("checkbox", { name: "Done" })).toBeChecked()
  await composer.press("End", typing)
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("> said so", typing)
  await expect(composer.locator("blockquote")).toHaveText("said so")
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("---", typing)
  await expect(composer.locator("hr")).toHaveCount(1)
  await composer.pressSequentially("end", typing)
  await page.screenshot({ path: "test-results/18g-blocks.png" })

  // It is sent as the markdown it was written as.
  await composer.press("Enter", typing)
  const written = [
    "# Plan",
    "- one",
    "- two",
    "1. first",
    "2. second",
    "- [x] ship it",
    "> said so",
    "---",
    "end",
  ].join("\n")
  await expect.poll(sent(thread, "ship it")).toBe(written)

  // Backspace at an item's start makes it text again. Back in the box by
  // a click, as a Person comes back from a message's Copy: the focus given
  // back alone leaves the page's caret where it was.
  await composer.click()
  await composer.pressSequentially("- gone", typing)
  await composer.press("Home", typing)
  // Keys outrun the selection's news to the editor, by more than a turn
  // on a slow machine: wait till the editor has the caret at the line's
  // start (issue #728).
  await expect.poll(() => editorCaret(composer)).toBe(0)
  await composer.press("Backspace", typing)
  await expect(items).toHaveCount(0)
  await expect(composer.locator("p")).toHaveText("gone")
})

test("``` and Enter starts code: coloured, its language picked, left by its fence", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const block = composer.locator("[data-code]")

  await composer.pressSequentially("```ts")
  await composer.press("Enter")
  await expect(block).toHaveCount(1)
  const language = composer.getByRole("combobox", { name: "Language" })
  await expect(language).toHaveValue("typescript")
  // In code, Enter starts a line as far in as the one before; Shift+Tab
  // moves it out.
  await composer.pressSequentially("if (a) {")
  await composer.press("Enter")
  await composer.pressSequentially("  go()")
  await composer.press("Enter")
  await composer.pressSequentially("}")
  await composer.press("Shift+Tab")
  // Shiki colours it.
  await expect(block.locator("span[style*='--sdm-c']").first()).toBeVisible()
  // Enter after the closing fence leaves the code.
  await composer.press("Enter")
  await composer.pressSequentially("```")
  await composer.press("Enter")
  await composer.pressSequentially("done")
  await language.selectOption("python")
  await page.screenshot({ path: "test-results/18h-code.png" })

  await composer.getByText("done").click()
  await composer.press("End")
  await composer.press("Enter")
  const written = "```python\nif (a) {\n  go()\n}\n```\ndone"
  await expect.poll(sent(thread, "go()")).toBe(written)
})

test("typed over chosen text, * styles it and ( goes round it; Shift+Tab takes an item out, then is plan mode's", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const project = join(dir, "root", "Work", "src")
  mkdirSync(project, { recursive: true })
  writeFileSync(join(project, "main.ts"), "")
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  // Keys outrun the selection's news to the editor; let it arrive (issue
  // #728).
  const settle = () =>
    page.evaluate(() => new Promise((done) => setTimeout(done)))
  const choose = async (
    start: "Home" | "End",
    move: number,
    length: number
  ) => {
    await composer.press(start)
    const away = start === "Home" ? "ArrowRight" : "ArrowLeft"
    for (let at = 0; at < move; at += 1) await composer.press(away)
    for (let at = 0; at < length; at += 1) await composer.press(`Shift+${away}`)
    await settle()
  }

  await composer.pressSequentially("say word now")
  await choose("Home", 4, 4)
  await composer.press("*")
  await expect(composer.locator("em")).toHaveText("word")
  // Again, and it is bold.
  await composer.press("*")
  await expect(composer.locator("strong")).toHaveText("word")
  await expect(composer.locator("em")).toHaveCount(0)
  await choose("End", 0, 3)
  await composer.press("(")
  await expect(composer.locator("p")).toHaveText("say word (now)")

  // In a list, Shift+Tab takes an item out; at the start, it is plan
  // mode's, as everywhere else.
  await composer.press("End")
  await settle()
  await composer.press("Shift+Enter")
  await composer.pressSequentially("- item")
  const item = composer.locator("[data-item]")
  await composer.press("Tab")
  await expect(item).toHaveCSS("padding-inline-start", /^[1-9]/)
  await composer.press("Shift+Tab")
  await expect(item).toHaveCSS("padding-inline-start", "0px")
  const planMode = thread.getByRole("button", { name: "Plan", exact: true })
  await expect(planMode).toBeHidden()
  await composer.press("Shift+Tab")
  await expect(planMode).toBeVisible()
  // With a file's name being typed, Tab picks it, as the list says.
  await composer.pressSequentially(" @mai")
  const files = page.getByRole("listbox", { name: "Files" })
  await expect(files.getByRole("option")).toHaveCount(1)
  await composer.press("Tab")
  await expect(composer.locator("[data-chip=file]")).toHaveText("main.ts")
  await expect(item).toHaveCSS("padding-inline-start", "0px")
  await page.screenshot({ path: "test-results/18i-wrap.png" })

  await composer.press("Enter")
  const said = thread.locator("[data-slot=bubble]").filter({ hasText: "item" })
  // Sent, it shows as the box did: the style, the item and the chip.
  await expect(said.locator("strong")).toHaveText("word")
  await expect(said).toContainText("say word (now)•item")
  await expect(said.locator("[data-chip=file]")).toHaveText("main.ts")
  await expect(said.locator("[data-chip=file]")).toHaveAttribute(
    "title",
    "src/main.ts"
  )
})

test("the box behaves: words typed or pasted in the Thread reach it, a long message waits, an IME's Enter is its own", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await expect(composer).toHaveAttribute(
    "aria-placeholder",
    /^Write to Fake AI\. @ files, \/ commands$/
  )
  await composer.fill("hello")
  await composer.press("Enter")
  const said = thread.getByText("You said: hello")
  await expect(said).toBeVisible()

  // A key typed after a click in the Thread goes into the box, and so
  // does text pasted there.
  await said.click()
  await expect(composer).not.toBeFocused()
  await page.keyboard.type("more")
  await expect(composer).toBeFocused()
  await expect(composer).toHaveText("more")
  await said.click()
  await page.evaluate(() => {
    const data = new DataTransfer()
    data.setData("text/plain", " words")
    const paste = { clipboardData: data, bubbles: true, cancelable: true }
    document.activeElement?.dispatchEvent(new ClipboardEvent("paste", paste))
  })
  await expect(composer).toHaveText("more words")

  // Enter while an IME composes is the IME's.
  await composer.evaluate((field) =>
    field.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Enter",
        isComposing: true,
        bubbles: true,
        cancelable: true,
      })
    )
  )
  await expect(composer).toHaveText("more words")

  // A message longer than a Harness takes says so, and is not sent.
  await composer.fill("x".repeat(120_001))
  const long = page.getByRole("alert").filter({ hasText: "limit" })
  await expect(long).toHaveText(
    "The message is 1 character over the 120,000-character limit. Shorten or split it before sending."
  )
  await expect(thread.getByRole("button", { name: "Send" })).toBeDisabled()
  await composer.press("End")
  await composer.press("Backspace")
  await expect(long).toBeHidden()
  await composer.fill("more words")
  await composer.press("Enter")
  await expect(thread.getByText("You said: more words")).toBeVisible()
})

test("a file dropped is kept and named in the message, a long paste is a file, and Mod+Shift+V pastes it as text", async () => {
  window = await startWindow()
  const { app, dir } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  const said = thread.getByText("You said: hello")
  await expect(said).toBeVisible()

  // A file dropped on the Thread is kept in the Project and named, as `@`
  // names a file.
  await said.evaluate((where) => {
    const data = new DataTransfer()
    data.items.add(
      new File(["# notes"], "my notes.md", { type: "text/markdown" })
    )
    const drop = { dataTransfer: data, bubbles: true, cancelable: true }
    where.dispatchEvent(new DragEvent("dragover", drop))
    where.dispatchEvent(new DragEvent("drop", drop))
  })
  const chips = composer.locator("[data-chip=file]")
  await expect(chips).toHaveText(["my-notes.md"])
  const path = await chips.first().getAttribute("title")
  // In the Project's data, not its folder (ADR 0026).
  expect(path!.startsWith(join(dir, "data", "projects"))).toBe(true)
  expect(path).toMatch(/\/files\/[^/]+\/my-notes\.md$/)
  expect(readFileSync(path!, "utf8")).toBe("# notes")

  // A text of 32 KiB or more pasted is kept as a file; Mod+Shift+V
  // pastes it as text.
  const long = "word ".repeat(7000)
  await app.evaluate(({ clipboard }, text) => clipboard.writeText(text), long)
  await composer.press("ControlOrMeta+v")
  await expect(chips).toHaveText(["my-notes.md", "pasted-text-1.txt"])
  const pasted = await chips.nth(1).getAttribute("title")
  expect(readFileSync(pasted!, "utf8")).toBe(long)
  await composer.press("ControlOrMeta+Shift+v")
  await expect
    .poll(async () => (await composer.textContent())?.length ?? 0)
    .toBeGreaterThan(long.length - 10)
  await expect(chips).toHaveCount(2)
  // The next is named on from those the message names.
  await composer.press("ControlOrMeta+v")
  await expect(chips.nth(2)).toHaveText("pasted-text-2.txt")
})

test("what the Agent does by itself shows in a turn of its own", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  // The turn ends; the task it started ends later, and the Agent goes on.
  await composer.fill("background long")
  await composer.press("Enter")
  await expect(thread.getByText("Fake AI went on by itself.")).toBeVisible()
  await expect(thread.getByText("The task finished.")).toBeVisible()
  await expect(thread.getByText(/^Working for \d+s$/)).toBeVisible()
  await composer.fill("and this")
  // A message reaches the Agent in its own turn too: it takes none, so
  // one goes as a turn of its own, which takes it over, sent now or
  // queued: the button is Send, not Steer, while its turn still runs
  // (ADR 0170).
  await expect(
    thread.getByRole("button", { name: "Send", exact: true })
  ).toBeVisible()
  await expect(thread.getByText(/^Working for \d+s$/)).toBeVisible()
  await page.screenshot({ path: "test-results/18-by-itself.png" })
  await composer.press("Enter")
  await expect(thread.getByText("You said: and this")).toBeVisible()
  await expect(thread.getByText(/^Working for/)).toBeHidden()
})

test("an Agent starts a Thread, its answer comes back, and each names the other's Thread, which opens it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  // The Agent of "hello" calls `send`, as its Harness would.
  await agentSays(window, "send", { harness: "fake", text: "look around" })
  const answer = thread.getByRole("button", {
    name: "Answered by look around",
  })
  await expect(answer).toBeVisible()
  await page.screenshot({ path: "test-results/18j-answer-from.png" })
  await answer.click()
  const asked = page.getByRole("region", { name: "look around" })
  await asked.getByRole("button", { name: "Asked by hello" }).click()
  const hello = page.getByRole("region", { name: "hello" })
  await expect(hello).toHaveAttribute("data-focused", "true")

  // The Agent of "look around" tells "hello" something, with no reply
  // asked (ADR 0166, decision 5): the message says who told it.
  const { tasks } = (await agentAnswers(window, "tasks", {})) as {
    tasks: { id: string; title: string }[]
  }
  const first = tasks.find((task) => task.title === "hello")!
  // Its words are a message's: its lines stay, and shell text is no
  // formula (#2409).
  await agentSays(window, "tell", {
    task: first.id,
    text: "all clear in $HOME and $PATH\nnothing left",
  })
  await expect(
    hello.getByRole("button", { name: "Told by look around" })
  ).toBeVisible()
  // Folded to its first line until a click.
  await hello.getByRole("button", { name: /^all clear in/ }).click()
  const told = hello.locator("[data-quotable]", { hasText: "nothing left" })
  await expect(told).toHaveText("all clear in $HOME and $PATH\nnothing left", {
    useInnerText: true,
  })
  await page.screenshot({ path: "test-results/18k-told-by.png" })
})

test("an Agent shows a Visual in its Thread: its page runs apart from Banda, in the look's colours, as tall as it is", async () => {
  window = await startWindow({ browser: !!CHROMIUM })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("wait")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()

  // A page with a script, the look's colour, and a height of its own.
  const html = `<!doctype html><html><head><style>
    .box { height: 260px; background: var(--primary); border-radius: var(--radius) }
  </style></head><body><div class="box"></div><p id="said">…</p><script>
    let cookies = "cookies"
    try { document.cookie } catch { cookies = "no cookies" }
    document.getElementById("said").textContent =
      "ran, " + typeof window.bandaEngine + ", " + cookies
  </script></body></html>`
  // The frame's height as it first shows, before its page loads.
  await page.evaluate(() => {
    const seen = new MutationObserver(() => {
      const frame = document.querySelector<HTMLIFrameElement>(
        'iframe[title="A mockup"]'
      )
      if (!frame) return
      ;(globalThis as { firstHeight?: string }).firstHeight = frame.style.height
      seen.disconnect()
    })
    seen.observe(document.body, { childList: true, subtree: true })
  })
  const said = await agentSays(window, "show_visual", {
    html,
    title: "A mockup",
    height: 120,
  })
  expect(said).toContain("Shown to your Person above your reply.")

  const frame = thread.locator('iframe[title="A mockup"]')
  await expect(frame).toBeVisible()
  const inside = frame.contentFrame()
  await expect(inside.locator("#said")).toHaveText("ran, undefined, no cookies")
  // It is an origin of its own, sandboxed: opaque to Banda's page.
  expect(await inside.locator("html").evaluate(() => origin)).toBe("null")
  // The look's primary colour, as Banda's page has it.
  const primary = await page.evaluate(() =>
    getComputedStyle(document.documentElement)
      .getPropertyValue("--primary")
      .trim()
  )
  const painted = await inside
    .locator(".box")
    .evaluate((box) =>
      getComputedStyle(box).getPropertyValue("--primary").trim()
    )
  expect(painted).toBe(primary)
  // The frame fits the page, not the height the Agent guessed.
  await expect
    .poll(async () => (await frame.boundingBox())?.height ?? 0)
    .toBeGreaterThan(280)
  // From its first paint, where the machine's browser is set up: it laid
  // the page out at the frame's width.
  const first = await page.evaluate(
    () => (globalThis as { firstHeight?: string }).firstHeight
  )
  if (CHROMIUM) expect(parseInt(first ?? "0")).toBeGreaterThan(280)
  await page.screenshot({ path: "test-results/18m-visual.png" })
})

test("a Visual opens over the window, zoomed, or as a Pane of its own beside its Thread", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("wait")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()
  const html = `<!doctype html><html><head><style>
    .box { height: 200px; background: var(--chart-1); border-radius: var(--radius) }
  </style></head><body><div class="box"></div></body></html>`
  await agentSays(window, "show_visual", { html, title: "Sales", height: 200 })

  const shown = thread.locator("figure").filter({
    has: page.locator('iframe[title="Sales"]'),
  })
  await expect(shown.locator("figcaption")).toHaveText("Sales")
  // Its ways to open it larger sit above the page, always shown, as a
  // reply's table and diagram's do (#3636), never covering its content.
  const look = shown.getByRole("button", { name: "Quick Look" })
  await expect(look).toBeVisible()
  const frame = shown.locator('iframe[title="Sales"]')
  await expect(frame.contentFrame().locator(".box")).toBeVisible()
  const controls = await look.boundingBox()
  const at = await frame.boundingBox()
  expect(controls!.y + controls!.height).toBeLessThanOrEqual(at!.y)
  await page.screenshot({ path: "test-results/18o-visual-buttons.png" })

  // Quick Look: its own Pane over the desk, zoomed on its keys as a
  // browser zooms; no Dialog of the Thread's.
  await look.click()
  const peek = page.locator("[data-peek]")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Sales")
  const big = peek.locator('iframe[title="Sales"]')
  await expect(big.contentFrame().locator(".box")).toBeVisible()
  const wide = await big.evaluate((frame) => frame.clientWidth)
  // Its keys at once, as Quick Look gives it the focus, and its bar.
  const scale = peek.getByRole("button", { name: "Zoom", exact: true })
  await expect(scale).toHaveText("100%")
  await page.keyboard.press("Control+Equal")
  await expect(scale).toHaveText("110%")
  await peek.getByRole("button", { name: "Zoom in" }).click()
  await expect(scale).toHaveText("125%")
  // Laid out narrower, drawn larger: as wide as before on screen.
  const zoomed = await big.evaluate((frame) => ({
    laid: frame.clientWidth,
    drawn: frame.getBoundingClientRect().width,
  }))
  expect(zoomed.laid).toBeCloseTo(wide / 1.25, -1)
  expect(zoomed.drawn).toBeCloseTo(wide, -1)
  await page.screenshot({ path: "test-results/18p-visual-quick-look.png" })
  // In its page too, the keys are its Pane's.
  await big.contentFrame().locator(".box").click()
  // Transient user activation expires after five seconds.
  await page.waitForTimeout(5_100)
  await page.keyboard.press("Control+Minus")
  await expect(scale).toHaveText("110%")
  await page.keyboard.press("Escape")
  await expect(peek).toBeHidden()
  await expect(page.getByRole("dialog", { name: "Sales" })).toHaveCount(0)

  // Open as Pane: a Pane of its own, beside the Thread, once.
  await shown.getByRole("button", { name: "Open as Pane" }).click()
  await expect(cardTab(page, "Sales")).toHaveCount(1)
  const pane = page.getByRole("region", { name: "Sales", exact: true })
  await expect(
    pane.locator('iframe[title="Sales"]').contentFrame().locator(".box")
  ).toBeVisible()
  await page.screenshot({ path: "test-results/18q-visual-pane.png" })
})

test("an Agent checks a Visual before it shows: its picture, its height and its console, laid out by the machine's browser in no window", async () => {
  test.skip(!CHROMIUM, "BANDA_CHROMIUM names no Chromium to run")
  window = await startWindow({ browser: true })
  const { app } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const windows = () =>
    app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().length)
  const before = await windows()

  const html = `<!doctype html><html><head><style>
    .box { height: 300px; background: var(--primary) }
  </style></head><body><div class="box"></div><script>
    console.log("only said")
    console.warn("careful")
    console.error("boom")
    nope()
  </script></body></html>`
  const said = await agentCalls(window, "preview_visual", {
    html,
    width: 390,
    appearance: "dark",
  })
  expect(said.isError, said.content[0]?.text).toBeFalsy()
  const [text, picture] = said.content as {
    type: string
    text?: string
    data?: string
    mimeType?: string
  }[]
  const checked = JSON.parse(text!.text!)
  expect(checked.width).toBe(390)
  // The box and the 8px gutter above and below it.
  expect(checked.height).toBe(316)
  expect(checked.console.map((line: { level: string }) => line.level)).toEqual([
    "warning",
    "error",
    "error",
  ])
  expect(checked.console[2].text).toContain("nope is not defined")
  expect(picture).toMatchObject({ type: "image", mimeType: "image/png" })
  const png = Buffer.from(picture!.data!, "base64")
  expect(png.subarray(1, 4).toString()).toBe("PNG")
  writeFileSync("test-results/18n-visual-checked.png", png)
  // The picture is as wide as asked and as tall as the page.
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([390, 316])
  // In light it is the look's other scheme: another picture.
  const light = await agentCalls(window, "preview_visual", {
    html,
    width: 390,
    appearance: "light",
  })
  expect((light.content[1] as { data: string }).data).not.toBe(picture!.data)
  expect(checked.appearances).toEqual(["dark"])
  expect(JSON.parse(light.content[0]!.text).appearances).toEqual(["light"])
  // Asked for neither, it is laid out in both, dark first.
  const both = await agentCalls(window, "preview_visual", { html, width: 390 })
  expect(JSON.parse(both.content[0]!.text)).toMatchObject({
    height: 316,
    appearances: ["dark", "light"],
  })
  expect(both.content.slice(1).map((part) => part.type)).toEqual([
    "image",
    "image",
  ])
  // A local image goes into the page, and loads there.
  const dot = join(window.dir, "dot.png")
  writeFileSync(
    dot,
    Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGOImHkHAAOAAg7PaQnHAAAAAElFTkSuQmCC",
      "base64"
    )
  )
  const inlined = await agentCalls(window, "preview_visual", {
    html: `<!doctype html><img src="${dot}" onload="console.warn('loaded ' + this.src.slice(0, 22))">`,
  })
  const loaded = JSON.parse(inlined.content[0]!.text)
  expect(loaded.console).toEqual([
    { level: "warning", text: "loaded data:image/png;base64," },
  ])
  expect(loaded.unread_images).toBeUndefined()
  // An image the page names that is not there is said; a page sized by
  // its frame is refused, with why.
  const gone = await agentCalls(window, "preview_visual", {
    html: '<!doctype html><img src="/nowhere/gone.png" alt="">',
  })
  expect(JSON.parse(gone.content[0]!.text).unread_images).toEqual([
    "/nowhere/gone.png: not found",
  ])
  const tall = await agentCalls(window, "preview_visual", {
    html: '<!doctype html><div style="height: 100vh"></div>',
  })
  expect(tall.isError).toBe(true)
  expect(tall.content[0]!.text).toContain("grow again and again")
  // It took no window, and the Thread shows nothing.
  expect(await windows()).toBe(before)
  await expect(thread.locator("iframe")).toHaveCount(0)
  // Shown with no height, it is laid out for one.
  await composer.fill("wait")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()
  const shown = await agentSays(window, "show_visual", { html, title: "Box" })
  expect(shown).toContain("Shown to your Person above your reply.")
  await expect(thread.locator('iframe[title="Box"]')).toBeVisible()
})

test("an Agent opens a Pane beside its Thread without the focus, a tab marked until the Person looks, and closes it", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const hello = page.getByRole("region", { name: "hello" })
  await expect(hello).toHaveAttribute("data-focused", "true")

  // It sees its Project's Panes, with what they show; it opened none.
  const seen = await agentAnswers(window, "panes", {})
  const mine = seen[0].columns[0].panes[0]
  expect(mine).toMatchObject({ kind: "agents.task", yours: false })

  // Naming this very Task opens the file in its card too (#4835).
  writeFileSync(join(dir, "root", "Work", "notes.md"), "The Agent's page\n")
  const { pane } = await agentAnswers(window, "open_pane", {
    kind: "files.file",
    args: { path: "notes.md" },
    beside: { pane: mine.id, side: "right" },
  })
  const opened = page.locator(`[data-tile="${pane}"]`)
  await expect(opened.getByText("The Agent's page")).toBeInViewport()
  await expect(composer).toBeFocused()
  const tabOf = (id: string) => nextCard(page).locator(`[data-carries="${id}"]`)
  await expect(opened).toHaveAttribute("data-marked", "true")
  await expect(hello).toHaveAttribute("data-focused", "true")
  await page.screenshot({ path: "test-results/18l-agent-opened.png" })
  // A browser is none of its to open: its pages open with browser_open,
  // on its machine (ADR 0132, slice 4).
  const browser = await agentCalls(window, "open_pane", {
    kind: "browser.browser",
    args: { url: "https://example.invalid/" },
  })
  expect(browser.isError).toBe(true)
  expect(browser.content[0]!.text).toContain("browser_open")
  // A terminal would run as the Person: an Agent opens none but with a
  // line typed, and nothing that runs by itself (ADR 0151).
  for (const args of [{}, { line: "ls\n" }, { line: "ls", typed: "ls" }]) {
    const terminal = await agentCalls(window, "open_pane", {
      kind: "terminal.terminal",
      args,
    })
    expect(terminal.isError).toBe(true)
  }
  // The line waits at the prompt: the Enter is the Person's.
  const ran = join(dir, "root", "Work", "ran-by-enter")
  const { pane: shell } = await agentAnswers(window, "open_pane", {
    kind: "terminal.terminal",
    args: { line: "touch ran-by-enter" },
  })
  const typed = page.locator(`[data-tile="${shell}"]`)
  await expect(typed).toHaveAttribute("data-marked", "true")
  await expect(hello).toHaveAttribute("data-focused", "true")
  await tabOf(shell).click()
  const whose = typed.getByText("An Agent typed this line. Enter runs it.")
  await expect(whose).toBeVisible()
  await page.screenshot({ path: "test-results/18l-agent-typed-a-line.png" })
  expect(existsSync(ran)).toBe(false)
  await typed.getByRole("region", { name: "Terminal screen" }).click()
  // The engine types it once the shell stands at its prompt, which the
  // canvas does not say: an Enter before that runs nothing.
  await expect
    .poll(async () => {
      await page.keyboard.press("Enter")
      return existsSync(ran)
    })
    .toBe(true)
  await expect(whose).toHaveCount(0)
  await agentAnswers(window, "close_pane", { pane: shell })
  await expect(typed).toHaveCount(0)
  // Nor is the Person's Pane its to close.
  expect(
    (await agentCalls(window, "close_pane", { pane: mine.id })).isError
  ).toBe(true)

  // The Person looks: the mark goes.
  await tabOf(pane).click()
  await expect(opened.getByText("The Agent's page")).toBeVisible()
  await expect(opened).toHaveAttribute("data-focused", "true")
  await expect(opened).not.toHaveAttribute("data-marked")
  await agentAnswers(window, "close_pane", { pane })
  await expect(opened).toHaveCount(0)
  await expect(hello).toBeVisible()
})

test("an Agent's Diff and file join its Task in the background without moving the Person or taking focus (ADR 0065, decision 7)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  // The Project's notes, changed since their commit, for its Diff.
  const project = join(dir, "root", "Work")
  writeFileSync(join(project, "notes.md"), "one\ntwo\nthree\n")
  git(project, "init", "-q")
  git(project, "add", "notes.md")
  git(project, "commit", "-qm", "Notes")
  writeFileSync(join(project, "notes.md"), "one\n2\nthree\nfour\n")
  // The Person starts writing in a different Task.
  await page.keyboard.press("Alt+Enter")
  const draft = page.getByRole("region", { name: "New Task" })
  const box = draft.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("still writing")
  await expect(thread).toBeHidden()

  const { pane: diff } = await agentAnswers(window, "open_pane", {
    kind: "git.diff",
    args: { scope: { kind: "changes" } },
  })
  const shown = page.locator(`[data-tile="${diff}"]`)
  await expect(shown).toHaveAttribute("data-marked", "true")
  await expect(shown).toBeHidden()
  const { pane: file } = await agentAnswers(window, "open_pane", {
    kind: "files.file",
    args: { path: "notes.md" },
  })
  const opened = page.locator(`[data-tile="${file}"]`)
  await expect(opened).toHaveAttribute("data-marked", "true")
  await expect(box).toBeFocused()
  await expect(box).toHaveText("still writing")
  await expect(thread).toBeHidden()

  await lineOf(page, "hello").click()
  await expect(thread).toBeInViewport()
  const tabs = nextCard(page).locator("[data-carries]").getByRole("tab")
  await expect(tabs).toHaveCount(2)
  await expect(tabs.first()).toHaveAttribute("data-pane", diff)
  await expect(tabs.first()).toHaveAttribute("aria-selected", "true")
  await expect(tabs.last()).toHaveAttribute("data-pane", file)
  await expect(tabs.last().getByRole("status")).toHaveText("Opened by an Agent")
  await expect(opened).toBeHidden()
  await tabs.last().click()
  await expect(opened).toBeInViewport()
  await expect(opened).not.toHaveAttribute("data-marked")
  await page.screenshot({ path: "test-results/agent-tabs.png" })
})

test("an answer that comes while its Thread works waits in the queue, named by the Thread it comes from", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  // The Thread works on, so what comes into it waits its turn.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()

  await agentSays(window, "send", { harness: "fake", text: "look around" })
  const queue = thread.getByRole("list", { name: "Waiting messages" })
  const answer = queue.getByRole("button", { name: "Answered by look around" })
  await expect(answer).toBeVisible()
  await page.screenshot({ path: "test-results/18k-answer-waits.png" })
  await answer.click()
  const asked = page.getByRole("region", { name: "look around" })
  await expect(asked).toHaveAttribute("data-focused", "true")
})

test("keys.toml binds a key, frees one, and the bar names what is wrong", async () => {
  window = await startWindow({
    files: {
      "config/keys.toml":
        '[binds]\n"Alt+M" = "pane.new"\n"Alt+W" = "none"\n"Alt+J" = "pane.nothing"\n',
    },
  })
  const { page } = window
  await cardTask(window)
  const problem = page.getByRole("status", { name: /^The look: / })
  await expect(problem).toHaveAttribute(
    "aria-label",
    /keys\.toml:4:1: Alt\+J: Banda has no action pane\.nothing/
  )
  // Alt+M opens a New Task, as Alt+N still does.
  await page.keyboard.press("Alt+KeyM")
  const draft = page.getByRole("region", { name: "New Task" })
  await expect(draft).toHaveAttribute("data-focused", "true")
  // Alt+W is the Pane's now: nothing closes.
  await page.keyboard.press("Alt+KeyW")
  await page.waitForTimeout(300)
  await expect(draft).toBeVisible()
})

test("Alt+K is the key sheet: sections and families, and Tab binds or frees a key in keys.toml", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/keys.toml")
  const { composer } = await draftTask(window)
  await expect(composer).toBeFocused()
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  // Every action by section; a family is one row, which Enter goes into.
  await page.keyboard.press("Alt+KeyK")
  for (const section of ["Tasks", "Panes", "Banda"])
    await expect(menu.getByRole("group", { name: section })).toBeVisible()
  const focus = menu.getByRole("option", { name: /^Focus a Pane(?!,)/ })
  await expect(focus).toContainText("←")
  await page.screenshot({ path: "test-results/36-key-sheet.png" })
  await focus.click()
  await expect(menu.getByRole("option")).toHaveCount(4)
  await search.press("Backspace")

  // Tab, then Add a key: the next key pressed is bound, Alt+K too, and
  // written to keys.toml; the row shows it beside its own.
  await search.fill("over the whole window")
  await search.press("Tab")
  const acts = menu.getByRole("listbox", { name: "Actions" })
  await acts.getByRole("option", { name: "Add a key…" }).click()
  await expect(search).toHaveAttribute("placeholder", /^Press the keys for/)
  await search.press("KeyM")
  await expect(menu.getByRole("status")).toContainText(
    "hold Alt, Ctrl or Super"
  )
  await search.press("Alt+KeyK")
  await expect(menu.getByRole("status")).toContainText(
    "Alt+K runs “The Pane over the whole window, or back” now, not “Every action and its key”"
  )
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toContain('"Alt+K" = "pane.zoom"')
  await search.fill("over the whole window")
  const row = menu.getByRole("option").first()
  const keys = row.locator("[data-slot=menu-key]")
  await expect(keys).toHaveCount(2)
  await expect(keys.last()).toHaveAttribute("title", /^keys\.toml, line \d+$/)

  // Free Alt+K: it goes to the Pane.
  await search.press("Tab")
  await acts.getByRole("option", { name: "Free Alt+K" }).click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toContain('"Alt+K" = "none"')
  await expect(keys).toHaveCount(1)
})

test("the text size comes from look.toml", async () => {
  window = await startWindow({ look: "[font]\nsize = 16\n" })
  const root = window.page.locator("html")
  // 16px text: the root grows by 16/14, and the rest with it, each level
  // of the type scale too (ADR 0113, decision 3).
  await expect(root).toHaveCSS("--text-root", "18.286px")
  await expect(root).toHaveCSS("--ui-size", "16px")
  await expect(root).toHaveCSS("--meta-size", "13.714px")
  const size = await root.evaluate((e) =>
    parseFloat(getComputedStyle(e).fontSize)
  )
  expect(size).toBeCloseTo(18.286, 1)
})

/** Waits until `tiles` stand still: each where and as big as it was. */
async function settled(...tiles: Locator[]) {
  let was = ""
  await expect
    .poll(async () => {
      const boxes = await Promise.all(tiles.map((tile) => tile.boundingBox()))
      const now = JSON.stringify(
        boxes.map((box) => box && [box.x, box.y, box.width, box.height])
      )
      const still = now === was
      was = now
      return still
    })
    .toBe(true)
}

type Kept = {
  project?: string
  columns: { group?: string; panes: { id: string; kind: string }[] }[]
}

/**
 * Two Tasks with a loose terminal between them, in free Flow. Change to
 * row and use the arrangement actions, the same ones the CLI runs.
 */
async function freeThenRow(window: Window) {
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  window.banda("act", "workspace.new")
  await expect(nextCard(page).getByText("Nothing open")).toBeVisible()
  await openTerminal(page)
  const other = await draftTask(window)
  await other.composer.fill("again")
  await other.composer.press("Enter")
  await expect(other.thread.getByText("You said: again")).toBeVisible()
  window.banda("act", "flow.pick", "--args", JSON.stringify({ flow: "row" }))
  await expect
    .poll(() => textOf(join(window.dir, "config/tiling.toml")))
    .toContain('flow = "row"')
  const workspaces = () =>
    JSON.parse(window.banda("call", "workspaces.list")).ok.workspaces as Kept[]
  const standing = () =>
    workspaces()
      .filter((workspace) => workspace.columns.length > 0)
      .map((workspace) =>
        workspace.columns.map((c) => c.panes.map((pane) => pane.id))
      )
  return {
    arrange: () => window.banda("act", "workspaces.arrange"),
    unarrange: () => window.banda("act", "workspaces.unarrange"),
    workspaces,
    standing,
  }
}

test("Arrange by Project puts a Project's terminal first on its workspace, in no Group, and its Agents after it (ADR 0102, decision 9; ADR 0134, decision 3)", async () => {
  window = await startWindow({ files: FREE })
  const { arrange, workspaces } = await freeThenRow(window)

  // Arranged by the same action, on Work's workspace as the engine keeps
  // it: the terminal first, in no Group, and each Thread its Group.
  const work = projectId(window, "Work")
  const works = () =>
    workspaces().find((workspace) => workspace.project === work)
  const arranged = () => {
    const home = works()
    return {
      kinds: home?.columns.map((c) => c.panes.map((pane) => pane.kind)),
      loose: home !== undefined && home.columns[0]?.group === undefined,
      groups: new Set(home?.columns.map((c) => c.group ?? "none")).size,
    }
  }
  await arrange()
  await expect.poll(arranged).toEqual({
    kinds: [["terminal.terminal"], ["agents.task"], ["agents.task"]],
    loose: true,
    groups: 3,
  })

  // Again, nothing moves.
  const before = works()
  await arrange()
  expect(works()).toEqual(before)
})

test("Arrange by Project's toast undoes it and restores focus (ADR 0102, decision 9)", async () => {
  window = await startWindow({ files: FREE })
  const { page } = window
  const { arrange, standing } = await freeThenRow(window)
  const toasts = page
    .getByRole("region", { name: "Notifications" })
    .getByRole("listitem")
  const arranged = toasts.filter({ hasText: "Arranged by Project" })
  const before = standing()
  // The Pane in front, which the view brings back along with it.
  const again = page
    .locator("[data-next-card]")
    .getByRole("region", { name: "again", exact: true })

  // Undo, on the toast: every Pane back where it stood.
  await arrange()
  await expect.poll(standing).not.toEqual(before)
  await arranged.getByRole("button", { name: "Undo" }).click()
  await expect.poll(standing).toEqual(before)
  await expect(arranged).toBeHidden()
  await expect(again).toHaveAttribute("data-focused", "true")

  // The card keeps Undo's shortcut only while the toast offers it.
  // The message box gets its own Undo first (#5050).
  await arrange()
  await expect.poll(standing).not.toEqual(before)
  await arranged.hover()
  const chat = again.getByRole("textbox", { name: "Message to Fake AI" })
  await chat.press("a")
  await expect(chat).toHaveText("a")
  await chat.press("ControlOrMeta+z")
  await expect(chat).toHaveText("")
  await expect(arranged).toBeVisible()
  expect(standing()).not.toEqual(before)
  await sidebarOf(page).getByRole("listbox").press("ControlOrMeta+z")
  await expect.poll(standing).toEqual(before)
  await expect(arranged).toBeHidden()

  // Arranged already: it says so, with nothing to undo.
  await arrange()
  await arrange()
  await expect(toasts.filter({ hasText: "Already arranged" })).toBeVisible()
})

test("Arrange by Project's Undo is refused once a Pane closed since, in the engine's words, and nothing moves (ADR 0102, decision 9)", async () => {
  window = await startWindow({ files: FREE })
  const { page } = window
  const { arrange, unarrange, standing, workspaces } = await freeThenRow(window)
  const before = standing()
  await arrange()
  await expect.poll(standing).not.toEqual(before)
  const arranged = standing()
  // A Task's Agent stays on Alt+W. Close the loose terminal instead.
  const terminal = workspaces()
    .flatMap((one) => one.columns.flatMap((column) => column.panes))
    .find((pane) => pane.kind === "terminal.terminal")!
  await window.asWindow("workspaces.close", { pane: terminal.id })
  await expect.poll(() => standing().flat(2).length).toBe(2)
  const closed = standing()
  expect(closed).not.toEqual(arranged)

  // The same action as the toast's Undo.
  await unarrange()
  await expect(
    page
      .getByRole("region", { name: "Notifications" })
      .getByRole("listitem")
      .filter({ hasText: "Can't undo: the workspaces changed." })
  ).toBeVisible()
  expect(standing()).toEqual(closed)
})

/** Moves the New Thread in `scope` from the Project `from` to the one
 * whose name starts with `to`, by its picker. */
async function pickProject(scope: Locator, from: string, to: string) {
  await scope.getByRole("button", { name: `Project: ${from}` }).click()
  await scope
    .page()
    .getByRole("menu")
    .getByRole("menuitemradio", { name: new RegExp(`^${to}`) })
    .first()
    .click()
}

test("Run in a Task of no Project opens a terminal beside the chat even with a saved Solo preference (ADR 0102, decision 3)", async () => {
  window = await startWindow({
    files: { "config/tiling.toml": 'flow = "solo"\n' },
  })
  const { page } = window
  const { composer } = await scratchTask(window)
  const thread = nextCard(page)
    .locator("section[data-tile]")
    .filter({ has: page.getByRole("log") })
  // The reply starts with “You said: ”, so a fence cannot.
  await composer.fill("Some code:\n\n```bash\necho hi >> said.txt\n```")
  await composer.press("Enter")
  const block = thread.locator("[data-quotable] [data-streamdown=code-block]")
  await block.getByRole("button", { name: "Run", exact: true }).click()
  const terminal = terminalTile(page)
  await expect(terminal).toBeVisible()
  await expect(nextCard(page).locator("[data-carries]")).toHaveAttribute(
    "data-carries",
    (await terminal.getAttribute("data-tile"))!
  )
  await expect(thread).toBeInViewport()
})

test("the desk is Banda's own glass, made of the wallpaper", async () => {
  window = await startWindow({ look: GLASS })
  const { page, dir } = window
  const root = page.locator("html")
  // No picture yet: the desk is solid.
  await expect(root).toHaveAttribute("data-material", "banda")
  await expect(root).not.toHaveAttribute("data-glass")
  wallpaper(dir)
  await expect(root).toHaveAttribute("data-glass", "")
  const drawn = () =>
    page.evaluate(
      () =>
        getComputedStyle(document.documentElement, "::before").backgroundImage
    )
  await expect.poll(drawn).toContain("app://banda/desk/wallpaper")
  // The desktop serves the look's picture, and no other file, whatever the
  // address asks for.
  const served = await page.evaluate(
    () =>
      new Promise<number>((done) => {
        const image = new Image()
        image.onload = () => done(image.naturalWidth)
        image.onerror = () => done(-1)
        image.src = "app://banda/desk/wallpaper?of=%2Fetc%2Fpasswd"
      })
  )
  expect(served).toBe(1)
  await page.screenshot({ path: "test-results/19b-banda-glass.png" })

  // What floats over the window is glass too: the Banda menu frosts what is
  // under it.
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const { composer } = await draftTask(window)
  await expect(composer).toBeVisible()
  // Menus stay solid over glass, with no blur under them (ADR 0075).
  await bandaMenu(page)
  await expect(menu).toHaveCSS("backdrop-filter", "none")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // Dark, the desk is made of the dark picture (ADR 0030).
  copyFileSync(join(dir, "config/wall.png"), join(dir, "config/night.png"))
  writeFileSync(
    join(dir, "config/look.toml"),
    `mode = "dark"\n${GLASS}wallpaper-dark = "night.png"\n`
  )
  await expect.poll(drawn).toContain("night.png")
  await expect(root).toHaveAttribute("data-glass", "")

  writeFileSync(join(dir, "config/look.toml"), `${GLASS}glass = false\n`)
  await expect(root).not.toHaveAttribute("data-glass")
  await bandaMenu(page)
  await expect(menu).toHaveCSS("backdrop-filter", "none")
})

test("the system's glass is its material, with Banda's grain over it", async () => {
  window = await startWindow({
    look: '[desk]\nmaterial = "system"\n',
  })
  const { page } = window
  const root = page.locator("html")
  // On Linux the window lets the desktop through for the compositor to
  // blur; Banda draws no picture, and lays its tint and grain over it.
  await expect(root).toHaveAttribute("data-material", "system")
  await expect(root).toHaveAttribute("data-glass", "")
  const drawn = await page.evaluate(() => ({
    picture: getComputedStyle(document.documentElement, "::before")
      .backgroundImage,
    grain: getComputedStyle(document.body, "::before").opacity,
  }))
  expect(drawn.picture).toBe("none")
  expect(drawn.grain).toBe("0.04")

  // The grain adds texture without painting coloured speckles on the desk.
  const grain = await page.evaluate(async () => {
    const { backgroundImage } = getComputedStyle(document.body, "::before")
    const tile = new Image()
    tile.src = JSON.parse(backgroundImage.slice(4, -1))
    await tile.decode()
    const canvas = document.createElement("canvas")
    canvas.width = tile.naturalWidth
    canvas.height = tile.naturalHeight
    const ctx = canvas.getContext("2d")!
    ctx.fillStyle = "gray"
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    ctx.drawImage(tile, 0, 0)
    const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height)
    const shades = new Set<number>()
    let neutral = true
    for (let i = 0; i < data.length; i += 4) {
      shades.add(data[i])
      if (data[i] !== data[i + 1] || data[i] !== data[i + 2]) neutral = false
    }
    return { neutral, shades: shades.size }
  })
  expect(grain.neutral).toBe(true)
  expect(grain.shades).toBeGreaterThan(1)
})

test("the window takes its look from look.toml, and again on each save", async () => {
  window = await startWindow({
    look: '[gaps]\ninner = 12\n[colors]\naccent = "#c2410c"\n',
  })
  const { page, dir } = window
  const file = join(dir, "config/look.toml")
  // Each settings file's schema is there for an editor (ADR 0016).
  await expect
    .poll(() => existsSync(join(dir, "config/schemas/look.schema.json")))
    .toBe(true)
  const { thread } = await draftTask(window)
  const root = page.locator("html")
  await expect(root).toHaveCSS("--gap-inner", "12px")
  // What has the focus takes the accent.
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(root).toHaveCSS("--focus", "#c2410c")
  await page.screenshot({ path: "test-results/19-look.png" })

  // A broken file keeps the last good look, and the bar names its line.
  writeFileSync(file, "[gaps]\ninner = oops\n")
  const problem = page.getByRole("status", { name: /^The look: / })
  await expect(problem).toHaveAttribute("aria-label", /look\.toml:2:9: /)
  await expect(root).toHaveCSS("--gap-inner", "12px")

  writeFileSync(file, 'mode = "dark"\n[gaps]\ninner = 20\n')
  await expect(root).toHaveCSS("--gap-inner", "20px")
  await expect(root).toHaveClass(/\bdark\b/)
  await expect(problem).toBeHidden()
  await page.screenshot({ path: "test-results/20-look-dark.png" })
})

test("a Thread that finishes while the Person is elsewhere calls them with a sound", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const notes = await countNotes(page)

  // A turn the Person watches end makes no sound.
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect(thread.getByText("Fake AI is working…")).toBeHidden()
  await page.waitForTimeout(500)
  expect(await notes()).toBe(0)

  // One that ends while they are in another Thread does.
  await sendAndLeave(page, composer, "slow hello")
  await expect(page.getByRole("region", { name: "New Task" })).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await expect.poll(notes).toBeGreaterThan(0)
})

test("[sound] in look.toml chooses the sounds: off is silence", async () => {
  window = await startWindow({ look: '[sound]\nfamily = "off"\n' })
  const { page } = window
  const { composer } = await draftTask(window)
  const notes = await countNotes(page)
  await sendAndLeave(page, composer, "slow hello")
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await page.waitForTimeout(500)
  expect(await notes()).toBe(0)
})

test("a Thread that finishes out of sight shows a toast, and it goes there", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")

  const calls = page.getByRole("region", { name: "Notifications" })
  const toast = calls.getByRole("listitem").filter({ hasText: "slow hello" })
  await expect(toast).toContainText("Done")
  await page.screenshot({ path: "test-results/23-toast.png" })

  await toast.getByRole("button", { name: "Open" }).click()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(toast).toBeHidden()
  // Seen: the sidebar's mark settles.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeHidden()
})

test("a Task at work as this machine's engine dies is told of once it is back, and one done before is not told again (#3728)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "wait here")
  await send(window, "hello")
  const toast = (title: string) =>
    toastsOf(page).getByRole("listitem").filter({ hasText: title })
  await expect(toast("hello")).toBeVisible()
  await expect(toast("hello")).toHaveCount(0, { timeout: 30_000 })

  const first = window.engine()!
  process.kill(first, "SIGKILL")
  await expect(toast("wait here")).toBeVisible({ timeout: 30_000 })
  // Nor with what the engine says next.
  await send(window, "another")
  await expect(toast("another")).toBeVisible()
  await expect(toast("hello")).toHaveCount(0)
})

test("a click anywhere on a toast does what its button does (ADR 0056)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")

  const calls = page.getByRole("region", { name: "Notifications" })
  const toast = calls.getByRole("listitem").filter({ hasText: "slow hello" })
  await toast.getByText("Done").click()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(toast).toBeHidden()
})

test("a second Question of a Task is told of as it is asked, by a toast of its own, and each goes as it is answered (#3760)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "hello")
  const task = threadNamed(window, "hello")!.id
  const asks = (title: string) =>
    call(window, "agents.ask", {
      task,
      title,
      about: "The plan has both.",
      choices: [{ name: "Yes" }, { name: "No" }],
    })
  const calls = toastsOf(page)
  const toast = (title: string) =>
    calls.getByRole("listitem").filter({ hasText: title })

  asks("Keep the old rows?")
  await expect(toast("Keep the old rows?")).toBeVisible()
  asks("Push it now?")
  await expect(toast("Push it now?")).toBeVisible()
  await expect(toast("Keep the old rows?")).toHaveCount(1)
  // Spread, both are read: a pile shows the newest whole.
  await calls.getByRole("listitem").first().hover()
  await page.screenshot({ path: "test-results/23-toast-two-questions.png" })
  // Its row is one, and says the first.
  const row = sidebarOf(page).getByRole("option", { name: /^hello/ })
  await expect(row).toHaveCount(1)
  await expect(row).toContainText("Keep the old rows?")

  // The first answered elsewhere, its toast goes and the second's stays.
  call(window, "agents.answer", {
    item: threadNamed(window, "hello")!.asking![0]!.item,
    choice: "accept",
    values: { answer: "1" },
  })
  await expect(toast("Keep the old rows?")).toHaveCount(0)
  await expect(toast("Push it now?")).toBeVisible()
  await expect(row).toContainText("Push it now?")
})

test("a Question is answered from its toast, which stays until then (ADR 0056)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  // It ends its turn, and asks at once after it by itself: out of sight,
  // as the Person left with the message.
  await composer.fill("background asks")
  await composer.press("Enter")
  await page.keyboard.press("Alt+Enter")

  const calls = page.getByRole("region", { name: "Notifications" })
  const toast = calls.getByRole("listitem").filter({ hasText: "Asks you" })
  await expect(toast).toBeVisible()
  await expect(toast.getByRole("button", { name: "Reject" })).toBeVisible()
  await page.screenshot({ path: "test-results/23-toast-question.png" })
  await toast.getByRole("button", { name: "Allow", exact: true }).click()
  await expect(toast).toBeHidden()
  // Answered, it asks no more.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /background asks/ })
  ).not.toHaveAccessibleName(/, Asks, /)
})

test("Threads done while one's toast shows join it in one toast, a line each (ADR 0056)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(page.getByRole("region", { name: "slow hello" })).toBeVisible()
  await page.keyboard.press("Alt+Enter")
  const second = page
    .getByRole("region", { name: "New Task" })
    .getByRole("textbox", { name: "Message to Fake AI" })
  await expect(second).toBeFocused()
  await second.fill("slow again")
  await second.press("Enter")
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow again/ })
  ).toBeVisible()
  // Both finish out of sight, under a New Task.
  await page.keyboard.press("Alt+Enter")

  const calls = page.getByRole("region", { name: "Notifications", exact: true })
  const joined = calls.getByRole("listitem").filter({ hasText: "2 Tasks done" })
  await expect(joined).toContainText("slow hello")
  await expect(joined).toContainText("slow again")
  // Each shows once: in the joined toast, not in one of its own.
  await expect(
    calls.getByRole("listitem").filter({ hasText: "slow hello" })
  ).toHaveCount(1)
})

test("the bell shows the last toasts again, under Quiet, and Esc or a button closes them (ADR 0048, #4436)", async () => {
  window = await startWindow()
  const { page } = window
  const bell = page
    .getByRole("banner")
    .getByRole("button", { name: "Notifications" })
  const last = page.getByRole("region", { name: "The last notifications" })
  const { composer } = await draftTask(window)
  // Nothing yet.
  await bell.click()
  await expect(last).toContainText("Nothing yet")
  await page.keyboard.press("Escape")
  await expect(last).toBeHidden()

  await sendAndLeave(page, composer, "slow hello")
  const calls = page.getByRole("region", { name: "Notifications", exact: true })
  await expect(calls).toContainText("slow hello")
  // Shown again, it shows once: in the bell's card, not in the window's.
  await bell.click()
  await expect(last).toContainText("slow hello")
  const again = last
  await expect(calls).toBeHidden()
  await page.screenshot({ path: "test-results/23-bell.png" })
  await bell.click()
  await expect(last).toBeHidden()

  await bell.click()
  await again.getByRole("button", { name: "Open", exact: true }).click()
  await expect(last).toBeHidden()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
})

test("the bell shows a call told on the desktop too, and a [bar] without it hides it (ADR 0048)", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName("New Task")
  await setInFront(page, false)
  await expect.poll(async () => (await desktopOf(app)).shown.length).toBe(1)
  await setInFront(page, true)
  await page
    .getByRole("banner")
    .getByRole("button", { name: "Notifications" })
    .click()
  await expect(
    page.getByRole("region", { name: "The last notifications" })
  ).toContainText("slow hello")
  await window.close()

  window = await startWindow({
    look: '[bar]\nright = ["terminal.ports"]\n',
  })
  await expect((await draftTask(window)).composer).toBeVisible()
  await expect(
    window.page
      .getByRole("banner")
      .getByRole("button", { name: "Notifications" })
  ).toBeHidden()
})

test("a Thread that finishes on screen makes its sound, and no toast", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  const notes = await countNotes(page)
  await composer.fill("slow hello")
  await composer.press("Enter")
  // The focus in Files, beside its Agent, which stays in sight.
  await page.keyboard.press("Alt+KeyE")
  await expect(page.getByRole("region", { name: "slow hello" })).toBeInViewport(
    { ratio: 0.5 }
  )
  await expect.poll(notes).toBeGreaterThan(0)
  // A toast would be told with the sound (`tell`): a moment after it,
  // none has come.
  await page.waitForTimeout(1_000)
  await expect(
    page.getByRole("region", { name: "Notifications", exact: true })
  ).toBeHidden()
})

test("Alt+U goes to the Thread that calls", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")
  const calls = page.getByRole("region", { name: "Notifications", exact: true })
  await expect(
    calls.getByRole("listitem").filter({ hasText: "slow hello" })
  ).toBeVisible()

  await page.keyboard.press("Alt+U")
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(calls).toBeHidden()
})

test("the bar's middle counts who works and who waits while the sidebar is closed, and a card of the small inbox they open opens its Thread", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  const bar = page.getByRole("banner")
  // Its numbers first.
  const counts = bar.getByRole("button", { name: /^\d+ (at work|done)/ })
  await sendAndLeave(page, composer, "slow hello")
  // The sidebar shows the same, so the bar leaves it out.
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
  await expect(counts).toBeHidden()

  // Alt+A hides it.
  await page.keyboard.press("Alt+A")
  await expect(
    bar.getByRole("button", { name: "1 at work", exact: true })
  ).toBeVisible()
  const done = bar.getByRole("button", { name: "1 done" })
  await expect(done).toBeVisible()
  await page.screenshot({ path: "test-results/25-bar-counts.png" })

  await done.click()
  const row = page
    .getByRole("dialog", { name: "Inbox" })
    .getByRole("option", { name: /slow hello/ })
  await expect(row).toBeVisible()
  await page.screenshot({ path: "test-results/25-bar-counts-list.png" })
  await row.click()
  const thread = page.getByRole("region", { name: "slow hello" })
  await expect(thread).toHaveAttribute("data-focused", "true")
  // Seen, it is counted no more; with nothing to count, the calm square
  // stays where the counts were.
  await expect(counts).toBeHidden()
  await expect(
    bar.getByRole("img", { name: "Nothing waits for you, nothing works" })
  ).toBeVisible()
})

test("the bar's widgets stand where look.toml's [bar] lists them, and an id it has no widget for is named at its line", async () => {
  window = await startWindow({
    look: '[bar]\ncenter = []\nright = ["sidebar.counts", "git.brnch"]\n',
  })
  const { page } = window
  await draftTask(window)
  const bar = page.getByRole("banner")
  await page.keyboard.press("Alt+A")
  // The counts' calm square stands on the right now, the middle empty.
  const calm = bar.getByRole("img", {
    name: "Nothing waits for you, nothing works",
  })
  await expect(calm).toBeVisible()
  const width = page.viewportSize()!.width
  expect((await calm.boundingBox())!.x).toBeGreaterThan(width * 0.75)
  await expect(
    bar.getByRole("status", {
      name: /^The look: .*look\.toml:3:1: bar\.right names "git\.brnch", and no module has that widget$/,
    })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/25-bar-widgets.png" })
})

test("with Alt held, the mouse moves a widget along the bar, and writes [bar] (ADR 0064)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/look.toml")
  const written = () => (existsSync(file) ? readFileSync(file, "utf8") : "")
  await draftTask(window)
  const bar = page.getByRole("banner")
  const mark = bar.getByRole("button", { name: /^Banda(:|$)/ })
  await page.keyboard.press("Alt+A")
  // A key waits for nothing: the Banda menu
  // that made Work is gone, its backdrop with it, before the mouse presses.
  await expect(page.locator('[data-slot="dialog-overlay"]')).toHaveCount(0)
  const calm = bar.getByRole("img", {
    name: "Nothing waits for you, nothing works",
  })
  await expect(calm).toBeVisible()
  const width = page.viewportSize()!.width
  const drag = async (what: Locator, x: number) => {
    const box = (await what.boundingBox())!
    const y = box.y + box.height / 2
    await page.keyboard.down("Alt")
    await page.mouse.move(box.x + box.width / 2, y)
    await page.mouse.down()
    await page.mouse.move(x, y, { steps: 12 })
    await page.mouse.up()
    await page.keyboard.up("Alt")
  }
  // The counts go from the middle to the right's end.
  await drag(calm, width - 6)
  await expect.poll(written).toMatch(/^center = \[\]$/m)
  await expect.poll(written).toMatch(/^right = \[.*"sidebar\.counts"\]$/m)
  await expect
    .poll(async () => (await calm.boundingBox())!.x)
    .toBeGreaterThan(width * 0.75)
  // Without Alt, a click is a click: the Mark shows the sidebar again.
  await mark.click()
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/26-bar-arranged.png" })
})

test("a Thread that finishes behind another window sends a system notification, and its click goes there", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName("New Task")
  await setInFront(page, false)

  // Its Pane has the focus, but the window is behind: it is not seen.
  await expect.poll(async () => (await desktopOf(app)).shown.length).toBe(1)
  const [notice] = (await desktopOf(app)).shown
  expect(notice).toMatchObject({
    title: "slow hello",
    body: "Done",
    answer: "Open",
    lasts: false,
  })
  expect(notice!.icon).toMatch(/^data:image\/png;base64,/)
  writeFileSync(
    "test-results/24-notice-icon.png",
    Buffer.from(notice!.icon!.split(",")[1]!, "base64")
  )
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const done = sidebar
    .getByRole("option", { name: /slow hello/ })
    .getByRole("img", { name: "Done" })
  await expect(done).toBeVisible()
  // Nor does its host, which every window reads, hold it seen (ADR 0096).
  const work = projectId(window, "Work")
  const listed = () =>
    JSON.parse(window.banda("call", "agents.tasks", "--project", work)).ok
      .tasks[0] as { seen?: string; latest: { turn: string } }
  expect(listed().seen).toBeUndefined()

  // The Person clicks it: the window is in front again, the Thread seen,
  // here and on its host.
  await setInFront(page, true)
  await clickNotice(app, notice!.key)
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(done).toBeHidden()
  await expect
    .poll(() => {
      const { seen, latest } = listed()
      return seen !== undefined && seen === latest.turn
    })
    .toBe(true)
  // Seen, its notice is taken back.
  await expect
    .poll(async () => (await desktopOf(app)).withdrawn)
    .toContain(notice!.key)
})

test("the desktop's Do Not Disturb leaves only the Marks", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  const notes = await countNotes(page)
  await setQuiet(app, true)
  await composer.fill("slow hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName("New Task")
  await setInFront(page, false)
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await page.waitForTimeout(500)
  expect((await desktopOf(app)).shown).toEqual([])
  expect(await notes()).toBe(0)
})

test("[notify] in look.toml chooses where a call is told: always the desktop, never a toast", async () => {
  window = await startWindow({
    look: '[notify]\nsystem = "always"\nwindow = "off"\ndetail = false\n',
  })
  const { app, page } = window
  const { composer } = await draftTask(window)
  await sendAndLeave(page, composer, "slow hello")

  // The window is in front, the Thread out of sight: a notice, no toast.
  await expect.poll(async () => (await desktopOf(app)).shown.length).toBe(1)
  expect((await desktopOf(app)).shown[0]).toMatchObject({
    title: "slow hello",
    body: "Done",
  })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(
    sidebar.getByRole("option", { name: /slow hello/ }).getByRole("img", {
      name: "Done",
    })
  ).toBeVisible()
  await expect(page.getByRole("region", { name: "Notifications" })).toBeHidden()
})

test("a Thread is archived from its row's menu, its Pane closes, and Alt+S brings it back", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  // By its name: opened again, it is another Pane.
  const thread = page.getByRole("region", { name: "hello", exact: true })
  await expect(thread).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const row = lineOf(page, "hello")
  await expect(row).toBeVisible()

  await row.click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Archive/ }).click()
  // In the Archive, folded until a click; its Pane is put away.
  const shelf = placeOf(sidebar, "Archive")
  await expect(row).toBeHidden()
  await leaveSidebar(page)
  const archive = shelf.first()
  await expect(thread).toBeHidden()
  await archive.click()
  const archived = shelf.getByRole("option", { name: /hello/ })
  await expect(archived).toBeVisible()
  await page.screenshot({ path: "test-results/25-archived.png" })

  // Its row opens it again, archived still; Alt+S on it brings it back,
  // out of the Archive.
  await archived.click()
  await leaveSidebar(page)
  await expect(thread).toBeVisible()
  await expect(archived).toBeVisible()
  await page.keyboard.press("Alt+S")
  await expect(shelf).toHaveCount(0)
  await expect(thread).toBeVisible()
  await expect(row).toBeVisible()

  // Alt+S archives the Thread in the focused Pane, and closes it.
  await page.keyboard.press("Alt+S")
  await expect(thread).toBeHidden()
  await expect(archived).toBeVisible()
})

/** The window drawn again, as soon after its start as the test goes: not
 * a start that broke (ADR 0039). */
async function drawnAgain(page: Page) {
  await page.evaluate(() => localStorage.removeItem("banda.starts"))
  await page.reload()
}

/** Work's Threads as their host lists them, which every window reads
 * (ADR 0096). */
function hostedOf(window: Window) {
  const work = projectId(window, "Work")
  return () =>
    (
      JSON.parse(window.banda("call", "agents.tasks", "--project", work))
        .ok as {
        tasks: {
          id: string
          title: string
          seen?: string
          archived?: { at: number }
          latest: { turn: string; state: string }
        }[]
      }
    ).tasks
}

/** In the page, whether the sidebar's list, its Archive folded, has a card
 * with `title`, and with `mark` on it when one is named. */
const rowIn = (title: string, mark?: string) =>
  `[...document.querySelectorAll('[data-sidebar-list] [data-card]')].some((row) => row.textContent.includes(${JSON.stringify(title)})${mark ? ` && row.querySelector('[role="img"][aria-label=${JSON.stringify(mark)}]') !== null` : ""})`

/** Follows `check`, a test of the page's as `rowIn` writes one, from now:
 * what it was at first, then each change as the page drew it, once
 * asked. */
async function followed(
  page: Page,
  check: string
): Promise<() => Promise<boolean[]>> {
  await page.evaluate(`(() => {
    const now = () => ${check}
    const was = [now()]
    const observer = new MutationObserver(() => {
      const is = now()
      if (is !== was.at(-1)) was.push(is)
    })
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true })
    globalThis.__followed = { was, observer }
  })()`)
  return () =>
    page.evaluate(`(() => {
      globalThis.__followed.observer.disconnect()
      return globalThis.__followed.was
    })()`)
}

test("a Thread's marks are its host's: unread and read, archived and back, each holds through a reload (ADR 0096)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).toHaveAccessibleName("hello")
  const hosted = hostedOf(window)
  const first = () => hosted()[0]!
  // It ended in sight: seen, on its host.
  await expect
    .poll(() => {
      const { seen, latest } = first()
      return latest.state === "done" && seen === latest.turn
    })
    .toBe(true)
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const row = lineOf(page, "hello")
  const done = row.getByRole("img", { name: "Done" })
  const shelf = placeOf(sidebar, "Archive")
  await expect(done).toBeHidden()
  // A New Task is in front, so nothing reads the Thread again.
  await page.keyboard.press("Alt+Enter")
  await expect(thread).toBeHidden()
  const menu = async (item: RegExp) => {
    await row.click({ button: "right" })
    await page.getByRole("menuitem", { name: item }).click()
    // The pointer leaves the list, which then is drawn as it is.
    await leaveSidebar(page)
  }

  // Unread: its host holds no seen, and the window drawn anew shows it so.
  await menu(/Mark as unread/)
  await expect(done).toBeVisible()
  await expect.poll(() => first().seen).toBeUndefined()
  await drawnAgain(page)
  await expect(done).toBeVisible()
  expect(first().seen).toBeUndefined()
  // Read: its host's latest turn that ended.
  await menu(/Mark as read/)
  await expect(done).toBeHidden()
  await expect
    .poll(() => {
      const { seen, latest } = first()
      return seen === latest.turn
    })
    .toBe(true)
  await drawnAgain(page)
  await expect(row).toBeVisible()
  await expect(done).toBeHidden()

  // Archived on its host, and still after a reload.
  await menu(/^Archive/)
  await expect(shelf).toHaveCount(1)
  await expect(row).toBeHidden()
  await expect.poll(() => first().archived).toBeDefined()
  await drawnAgain(page)
  await expect(shelf).toHaveCount(1)
  await expect(row).toBeHidden()
  // Back, on its host too, and still after a reload.
  await shelf.first().click()
  await shelf.getByRole("option", { name: /hello/ }).click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Unarchive/ }).click()
  // The pointer leaves the list, which then is drawn as it is.
  await leaveSidebar(page)
  await expect(shelf).toHaveCount(0)
  await expect(row).toBeVisible()
  await expect.poll(() => first().archived).toBeUndefined()
  await drawnAgain(page)
  await expect(row).toBeVisible()
  await expect(shelf).toHaveCount(0)
})

test("a Thread the focus only passes keeps its mark; one looked at for agents.toml's seen-after, or clicked, settles it (ADR 0096, decision 3)", async () => {
  // Long enough that a busy machine passes by in time.
  window = await startWindow({
    files: { "config/agents.toml": "seen-after = 5\n" },
  })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).toHaveAccessibleName("hello")
  const row = lineOf(page, "hello")
  const done = row.getByRole("img", { name: "Done" })
  // Typed in, and its turn ended while it had the focus: work that ends
  // is new to look at, so it shows Done first, and a click in it settles
  // it, on its host and in its row. A turn still at work is not Done
  // either, and if it ended after Alt+N, it would call, with "Mark as
  // read" in its menu.
  await expect(done).toBeVisible()
  await composer.click()
  const hosted = hostedOf(window)
  await expect
    .poll(() => {
      const { seen, latest } = hosted()[0]!
      return latest.state === "done" && seen === latest.turn
    })
    .toBe(true)
  await expect(row.getByRole("img", { name: "Working" })).toBeHidden()
  await expect(done).toBeHidden()
  await page.keyboard.press("Alt+Enter")
  await expect(thread).toBeHidden()
  const unread = async () => {
    await row.click({ button: "right" })
    await page.getByRole("menuitem", { name: /Mark as unread/ }).click()
    await leaveSidebar(page)
    await expect(done).toBeVisible()
  }
  await unread()

  // The focus passes through it, as Alt+Minus goes back and forth: still
  // Done.
  await page.keyboard.press("Alt+Minus")
  await expect(thread).toHaveAttribute("data-focused", "true")
  await page.keyboard.press("Alt+Minus")
  await expect(thread).toBeHidden()
  await page.waitForTimeout(5500)
  await expect(done).toBeVisible()

  // The focus stays on it for seen-after: seen.
  await page.keyboard.press("Alt+Minus")
  await expect(thread).toHaveAttribute("data-focused", "true")
  await page.waitForTimeout(2000)
  await expect(done).toBeVisible()
  await expect(done).toBeHidden({ timeout: 10_000 })

  // A click on it is a look: seen at once.
  await page.keyboard.press("Alt+Minus")
  await expect(thread).toBeHidden()
  await unread()
  await page.keyboard.press("Alt+Minus")
  await thread.getByText("You said: hello").click()
  await expect(done).toBeHidden({ timeout: 3000 })
})

test("from a far host, a mark shows at once and never flips back as its fact comes, and one the host refuses comes back with a toast (ADR 0096)", async () => {
  test.setTimeout(120_000)
  // What the engine says reaches the page 1.5 s late; what the page asks
  // reaches it at once.
  window = await startWindow({ latency: 1_500 })
  const { page } = window
  // The Project is known here before a New Task is asked for: one asked
  // for sooner starts in No Project.
  await addWork(window)
  await page.waitForTimeout(3_000)
  const { composer: draft } = await draftTask(window)
  await draft.fill("hello")
  await draft.press("Enter")
  const thread = page.getByRole("region", { name: "hello", exact: true })
  await expect(thread).toBeVisible()
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  const hosted = hostedOf(window)
  const its = () => hosted()[0]!
  await expect
    .poll(() => {
      // Its line is drawn before its engine knows it.
      const [one] = hosted()
      return one?.latest.state === "done" && one.seen === one.latest.turn
    })
    .toBe(true)
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const row = lineOf(page, "hello")
  const done = row.getByRole("img", { name: "Done" })
  const shelf = placeOf(sidebar, "Archive")
  await expect(row.getByRole("img", { name: "Working" })).toBeHidden()
  await expect(done).toBeHidden()
  // Long enough for the answer and the fact to come, both late.
  const heard = () => page.waitForTimeout(3_000)
  // At once: well before anything the host says could have come.
  const soon = { timeout: 1_000 }

  // Unread, in the Thread in focus: Done at once, and Done it stays.
  let was = await followed(page, rowIn("hello", "Done"))
  await page.keyboard.press("Alt+Shift+U")
  await expect(done).toBeVisible(soon)
  await expect.poll(() => its().seen).toBeUndefined()
  await heard()
  expect(await was()).toEqual([false, true])
  // Read again.
  was = await followed(page, rowIn("hello", "Done"))
  await page.keyboard.press("Alt+Shift+U")
  await expect(done).toBeHidden(soon)
  await expect.poll(() => its().seen).toBeDefined()
  await heard()
  expect(await was()).toEqual([true, false])

  // Archived: off the list and its Pane closed at once, before the host
  // answers (#974), and never back on the list.
  was = await followed(page, rowIn("hello"))
  await page.keyboard.press("Alt+S")
  await expect(thread).toBeHidden(soon)
  await expect(row).toBeHidden(soon)
  await expect(shelf).toHaveCount(1)
  await expect.poll(() => its().archived).toBeDefined()
  await heard()
  expect(await was()).toEqual([true, false])
  // Back, from its row in the Archive, folded again.
  await shelf.first().click()
  await shelf.getByRole("option", { name: /hello/ }).click()
  await expect(thread).toBeVisible()
  await shelf.first().click()
  await leaveSidebar(page)
  await composer.click()
  await expect(thread).toHaveAttribute("data-focused", "true")
  was = await followed(page, rowIn("hello"))
  await page.keyboard.press("Alt+S")
  await expect(row).toBeVisible(soon)
  await expect.poll(() => its().archived).toBeUndefined()
  await heard()
  expect(await was()).toEqual([false, true])

  // At work on its host, though not yet as the page heard it: the host
  // refuses the archive, a toast says why, and the row comes back; its
  // Pane, put away on the press, stays closed until it is opened again.
  await composer.click()
  await composer.fill("wait for it")
  await composer.press("Enter")
  await expect.poll(() => its().latest.state).toBe("running")
  await page.keyboard.press("Alt+S")
  await expect(thread).toBeHidden(soon)
  const toasts = page.getByRole("region", { name: "Notifications" })
  await expect(
    toasts.getByText("This Task is at work: archive it once its turn ends.")
  ).toBeVisible()
  const working = placeOf(sidebar, "Working").getByRole("option", {
    name: /hello/,
  })
  await expect(working).toBeVisible()
  await expect(shelf).toHaveCount(0)
  await expect(thread).toBeHidden()
  expect(its().archived).toBeUndefined()
  await working.click()
  await thread.getByRole("button", { name: "Stop", exact: true }).click()
  await expect.poll(() => its().latest.state).toBe("stopped")

  // Another window beats the open menu to Archive. The host accepts
  // our request but writes nothing. Its archive is not ours to undo.
  await expect(working).toBeHidden()
  await row.click({ button: "right" })
  const archive = page.getByRole("menuitem", { name: /^Archive/ })
  await expect(archive).toBeVisible()
  call(window, "agents.archive", { thread: its().id })
  await archive.click()
  await expect(thread).toBeHidden(soon)
  await heard()
  expect(its().archived).toBeDefined()
  expect(
    await toastsOf(page).getByRole("button", { name: "Undo" }).count()
  ).toBe(0)
})

test("the marks this window kept move to its host once, and its first list shows them moved (ADR 0096)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).toHaveAccessibleName("hello")
  // A Thread from outside, which this window never opened: unseen.
  const work = projectId(window, "Work")
  window.banda(
    "call",
    "agents.send",
    "--project",
    work,
    "--params",
    JSON.stringify({ harness: "fake", text: "from outside", settings: null })
  )
  const hosted = hostedOf(window)
  const titled = (title: string) => hosted().find((one) => one.title === title)!
  await expect
    .poll(() => hosted().map(({ latest }) => latest.state))
    .toEqual(["done", "done"])
  const outside = titled("from outside")
  expect(outside.seen).toBeUndefined()
  // hello, which the Person looked at, is seen on the host.
  await expect
    .poll(() => titled("hello").seen)
    .toBe(titled("hello").latest.turn)
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const hello = lineOf(page, "hello")
  const marked = lineOf(page, "from outside")
  await expect(marked.getByRole("img", { name: "Done" })).toBeVisible()

  // The old keys, as a window before ADR 0096 kept them: the outside
  // Thread seen; hello archived, and marked unread here after its Pane
  // told the host it was seen (step 2a); and no move gone yet.
  await page.evaluate(
    ({ seen, archived }) => {
      localStorage.setItem("banda.agents.seen", JSON.stringify(seen))
      localStorage.setItem("banda.sidebar.archived", JSON.stringify(archived))
      localStorage.removeItem("banda.marks.moved")
    },
    {
      seen: { [outside.id]: outside.latest.turn },
      archived: {
        [titled("hello").id]: { archived: true, at: Date.now() },
      },
    }
  )
  // From the window's first drawing on, whether the sidebar ever lists
  // hello, or the outside Thread as Done: what the host had before.
  await page.addInitScript(`(() => {
    const was = (globalThis.__before = { hello: false, done: false })
    new MutationObserver(() => {
      was.hello ||= ${rowIn("hello")}
      was.done ||= ${rowIn("from outside", "Done")}
    }).observe(document, { subtree: true, childList: true, attributes: true })
  })()`)
  await drawnAgain(page)

  const shelf = placeOf(sidebar, "Archive")
  await expect(shelf).toHaveCount(1)
  await expect(marked).toBeVisible()
  await expect(marked.getByRole("img", { name: "Done" })).toBeHidden()
  expect(await page.evaluate("globalThis.__before")).toEqual({
    hello: false,
    done: false,
  })
  // On the host, which every window reads; the Project moved, once.
  expect(titled("hello").archived).toBeDefined()
  expect(titled("from outside").seen).toBe(outside.latest.turn)
  // The unread made here went too: hello calls again, on every machine.
  await expect.poll(() => titled("hello").seen).toBeUndefined()
  const moved = await page.evaluate(() =>
    localStorage.getItem("banda.marks.moved")
  )
  expect(JSON.parse(moved!)).toEqual([work])

  // Brought back, it stays back at the next start: the old keys, there
  // still, move nothing again.
  await shelf.first().click()
  await shelf.getByRole("option", { name: /hello/ }).click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Unarchive/ }).click()
  // The pointer leaves the list, which then is drawn as it is.
  await leaveSidebar(page)
  await expect(shelf).toHaveCount(0)
  await expect(hello).toBeVisible()
  await expect.poll(() => titled("hello").archived).toBeUndefined()
  await drawnAgain(page)
  await expect(hello).toBeVisible()
  expect(titled("hello").archived).toBeUndefined()
})

test("what closes over a Pane leaves its keys: typed on a Thread with the Drawer lifted, and in a terminal after the Banda menu", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  // The lifted Drawer keeps a Thread of its own: this is the one in front.
  const thread = page.locator("[data-tile][data-focused=true]")
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })

  // The Drawer's Thread is under no layer. Lifted, the Drawer stays
  // mounted, and words typed on the Thread still reach its message box.
  const drawer = page.getByRole("dialog", { name: "Drawer" })
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await drawer.locator("[data-tile]").focus()
  await page.keyboard.type("dr")
  await expect(
    drawer.getByRole("textbox", { name: "Message to Fake AI" })
  ).toHaveText("dr")
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).not.toHaveAttribute("data-drawer")
  await thread.focus()
  await expect(composer).not.toBeFocused()
  await page.keyboard.type("zq")
  await expect(composer).toHaveText("zq")

  // A terminal reads keys only in its own field, whichever way the menu
  // was opened.
  await openNew(page, "Terminal")
  const screen = terminalTile(page).getByRole("region", {
    name: "Terminal screen",
  })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  const search = page
    .getByRole("dialog", { name: "Banda menu" })
    .getByRole("combobox", { name: "Search" })
  // Its field takes the keys, and Esc gives them back.
  const typedAfter = async (open: () => Promise<void>, file: string) => {
    await open()
    await expect(search).toBeFocused()
    await page.keyboard.press("Escape")
    await expect
      .poll(() =>
        page.evaluate(() => !!document.activeElement?.closest("[data-tile]"))
      )
      .toBe(true)
    await page.keyboard.type(`echo back > ${file}`)
    await page.keyboard.press("Enter")
    await expect
      .poll(() => read(join(dir, "root", "Work", file)))
      .toBe("back\n")
  }
  // Alt+Space opens it, the sidebar shown.
  await typedAfter(() => page.keyboard.press("Alt+Space"), "by-key.txt")
})

test("Alt+Space opens the Banda menu: it finds a Thread, and Alt+Enter starts one with the words", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName("New Task")
  const hello = await ownTile(page, thread)

  // Its key opens it, and Esc closes it.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await sidebar.screenshot({ path: "test-results/26-sidebar.png" })
  await page.keyboard.press("Alt+Space")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  await expect(menu.getByRole("group", { name: "Recent Tasks" })).toContainText(
    "hello"
  )
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // Alt+Space, the sidebar shown; the words find the Thread, and New
  // Thread with them waits last.
  await bandaMenu(page)
  const search = menu.getByRole("combobox", { name: "Search" })
  await search.fill("hel")
  await expect(menu.getByRole("option").first()).toContainText("hello")
  await expect(
    menu.getByRole("option", { name: /New Task: “hel”/ })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/26-banda-menu.png" })

  // Alt+Enter starts a Thread with the words.
  await search.fill("write a poem")
  await page.keyboard.press("Alt+Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByText("You said: write a poem")).toBeVisible()

  // A row that opens a Pane leaves the focus where that Pane puts it, in
  // its message box, once the menu has gone too: the menu gives the focus
  // back only where none is (#946).
  await bandaMenu(page)
  await search.fill("hello")
  await expect(menu.getByRole("option").first()).toContainText("hello")
  await page.keyboard.press("Enter")
  await expect(page.locator("[data-slot=dialog-content]")).toHaveCount(0)
  await expect(hello.composer).toBeFocused()

  // Alt+K opens it at its Actions, each with its key; Alt+K again closes it.
  await page.keyboard.press("Alt+K")
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "Show or hide the sidebar"
  )
  // Its long rows cut inside the card, which never scrolls sideways
  // (#4458).
  await expect
    .poll(() =>
      menu
        .locator("[role=option] .truncate")
        .evaluateAll((titles) =>
          titles.some((title) => title.scrollWidth > title.clientWidth)
        )
    )
    .toBe(true)
  expect(
    await menu.evaluate((card) => card.scrollWidth - card.clientWidth)
  ).toBe(0)
  await page.keyboard.press("Alt+K")
  await expect(menu).toBeHidden()
})

/** The tile of `thread` by its own mark, as another Thread's tile has
 * a composer too; and its composer. */
async function ownTile(page: Page, thread: Locator) {
  const tile = page.locator(
    `[data-tile="${await thread.getAttribute("data-tile")}"]`
  )
  return {
    thread: tile,
    composer: tile.getByRole("textbox", { name: "Message to Fake AI" }),
  }
}

test("the Person renames a Thread in place: a double click on its title, F2, and Rename… in its row (ADR 0077)", async () => {
  window = await startWindow()
  const { page } = window
  const first = await draftTask(window)
  await first.composer.fill("hello")
  await first.composer.press("Enter")
  await expect(first.thread).toHaveAccessibleName("hello")
  const { thread, composer } = await ownTile(page, first.thread)
  const header = thread.locator("header")
  const title = (name: string) =>
    header.getByRole("button", { name, exact: true })
  const field = header.getByRole("textbox", { name: "Title" })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const list = sidebar
  const width = async () => (await thread.boundingBox())?.width
  // Files beside it, so a double click on the header would widen one.
  await page.keyboard.press("Alt+KeyE")
  await composer.click()
  await settled(thread)
  const before = await width()

  // A double click on the title opens the field, its text selected; the
  // column stays as wide. Enter keeps it, in the header and the sidebar.
  await title("hello").dblclick()
  await expect(field).toBeFocused()
  await expect(field).toHaveValue("hello")
  expect(
    await field.evaluate((input: HTMLInputElement) => [
      input.selectionStart,
      input.selectionEnd,
    ])
  ).toEqual([0, 5])
  await page.screenshot({ path: "test-results/27-title-field.png" })
  await page.keyboard.type("Fix the   list ")
  await page.keyboard.press("Enter")
  await expect(title("Fix the list")).toBeVisible()
  await expect(list.getByRole("option", { name: /Fix the list/ })).toBeVisible()
  await settled(thread)
  expect(await width()).toBe(before)
  // The focus goes back where it was.
  await expect(composer).toBeFocused()

  // Esc leaves the old title.
  await title("Fix the list").dblclick()
  await field.fill("Not this")
  await field.press("Escape")
  await expect(field).toBeHidden()
  await expect(title("Fix the list")).toBeVisible()
  await expect(composer).toBeFocused()

  // F2 on the focused Thread, from its composer; an empty field gives
  // back the first message's title.
  await composer.click()
  await page.keyboard.press("F2")
  await expect(field).toBeFocused()
  await field.fill("")
  await field.press("Enter")
  await expect(title("hello")).toBeVisible()

  // Rename… in the row's menu opens the field in the row.
  await list.getByRole("option", { name: /hello/ }).click({ button: "right" })
  const menu = page.getByRole("menu", { name: "Task menu" })
  await menu.getByRole("menuitem", { name: /Rename…/ }).click()
  const rowField = sidebar.getByRole("textbox", { name: "Title" })
  await expect(rowField).toBeFocused()
  await rowField.fill("From the row")
  await rowField.press("Enter")
  await expect(title("From the row")).toBeVisible()

  // A click on the title of the focused Pane opens the Thread menu, with
  // its keys; Previous title brings the one before back.
  await title("From the row").click()
  await expect(menu).toBeVisible()
  await expect(menu.getByRole("menuitem")).toHaveText([
    /Rename…\s*F2/,
    /Suggest a title\s*Shift\+F2/,
    /Previous title/,
    /Mark as unread\s*Alt\+Shift\+U/,
    /Later…\s*Alt\+Z/,
    /Move to Project…/,
    "Side chat",
    /Archive thread\s*Alt\+S/,
  ])
  await page.screenshot({ path: "test-results/27-thread-menu.png" })
  await menu.getByRole("menuitem", { name: "Previous title" }).click()
  await expect(title("hello")).toBeVisible()

  // A click, then the second of a double click: the menu closes and the
  // field opens.
  await title("hello").click()
  await expect(menu).toBeVisible()
  await title("hello").dblclick()
  await expect(menu).toBeHidden()
  await expect(field).toBeFocused()
  await field.press("Escape")

  // In a Pane not in focus, the first click on its title only focuses it.
  await page.keyboard.press("Alt+ArrowRight")
  await expect(thread).toHaveAttribute("data-focused", "false")
  await title("hello").click()
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(menu).toBeHidden()
})

test("Suggest a title renames in one press with Undo, and Mark as unread calls again (ADR 0077)", async () => {
  window = await startWindow()
  const { page } = window
  const first = await draftTask(window)
  await first.composer.fill("hello")
  await first.composer.press("Enter")
  await expect(first.thread).toHaveAccessibleName("hello")
  const { thread, composer } = await ownTile(page, first.thread)
  const header = thread.locator("header")
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const row = sidebar.getByRole("option", { name: /, (Open|Done|Working), / })
  const toasts = page.getByRole("region", { name: "Notifications" })

  // From the Thread menu: the Harness's model names it, and a toast says
  // so; Undo gives back the first message's title.
  await header.getByRole("button", { name: "hello", exact: true }).click()
  await page.getByRole("menuitem", { name: /Suggest a title/ }).click()
  const renamed = toasts.getByText(/^Renamed to /)
  await expect(renamed).toBeVisible()
  const suggested = (await renamed.textContent())!.replace("Renamed to ", "")
  await expect(thread).toHaveAccessibleName(suggested)
  await expect(row).toContainText(suggested)
  await page.screenshot({ path: "test-results/28-suggested.png" })
  await toasts.getByRole("button", { name: "Undo" }).click()
  await expect(thread).toHaveAccessibleName("hello")
  await expect(row).toContainText("hello")

  // Shift+F2 does it too; again, the title already says it.
  await composer.click()
  await page.keyboard.press("Shift+F2")
  await expect(thread).toHaveAccessibleName(suggested)
  await expect(row).toContainText(suggested)
  await page.keyboard.press("Shift+F2")
  await expect(toasts.getByText("The title already says it")).toBeVisible()
  await expect(thread).toHaveAccessibleName(suggested)

  // Mark as unread: the Thread is done again, in its row and its header,
  // while it has the focus; Alt+Shift+U again reads it.
  const done = (where: Locator) => where.getByRole("img", { name: "Done" })
  await expect(done(row)).toBeHidden()
  await page.keyboard.press("Alt+Shift+U")
  await expect(done(row)).toBeVisible()
  await expect(done(header)).toBeVisible()
  await page.keyboard.press("Alt+Shift+U")
  await expect(done(row)).toBeHidden()

  // From the menu; leaving the Thread and coming back reads it.
  await header.getByRole("button", { name: suggested, exact: true }).click()
  await page.getByRole("menuitem", { name: /Mark as unread/ }).click()
  await expect(done(row)).toBeVisible()
  // The menu gone: as it closes it gives the focus back to its title, in
  // the Thread, which a New Thread drawn at once would lose (#901).
  await expect(page.getByRole("menu")).toBeHidden()
  await page.keyboard.press("Alt+Enter")
  await expect(thread).toBeHidden()
  await expect(done(row)).toBeVisible()
  await row.click()
  await expect(done(row)).toBeHidden()
})

test("the Banda menu goes into a Project, and Tab shows what a row can do", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName("New Task")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  // Enter goes into a Project: its new Thread, then its Threads; Backspace
  // in the empty field comes back out.
  await bandaMenu(page)
  await search.fill("work")
  await expect(menu.getByRole("option").first()).toContainText("Work")
  await search.press("Enter")
  await expect(menu.getByText("Work", { exact: true })).toBeVisible()
  await expect(menu.getByRole("option").first()).toContainText("New Task here")
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "hello"
  )
  await search.press("Backspace")
  await expect(menu.getByRole("group", { name: "Recent Tasks" })).toBeVisible()

  // Tab on a Thread shows its acts; Archive thread puts it away.
  await search.fill("hello")
  await search.press("Tab")
  const acts = menu.getByRole("listbox", { name: "Actions" })
  await expect(acts).toContainText("Open in a new window")
  // Esc shuts the act list, and the menu stays.
  await search.press("Escape")
  await expect(acts).toBeHidden()
  await expect(menu).toBeVisible()
  await search.press("Tab")
  await expect(acts).toContainText("Open in a new window")
  await page.screenshot({ path: "test-results/27-banda-menu-acts.png" })
  // Later… stands before it (ADR 0074): it is picked by its name.
  await expect(acts).toContainText("Later…")
  await acts.getByRole("option", { name: /Archive thread/ }).click()
  await expect(menu).toBeHidden()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(placeOf(sidebar, "Archive")).toHaveCount(1)
  await expect(thread).toBeHidden()
})

test("banda menu opens the Banda menu at a route, from outside the window", async () => {
  window = await startWindow()
  const { page, banda } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName("New Task")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  // At its Actions: the key sheet.
  banda("menu", "actions")
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "Show or hide the sidebar"
  )
  // In a Project, by its name, though the menu is open.
  banda("menu", "project.work")
  await expect(menu.getByText("Work", { exact: true })).toBeVisible()
  await expect(menu.getByRole("group", { name: "Tasks" })).toContainText(
    "hello"
  )
  // Other words are typed in.
  banda("menu", "hello")
  await expect(search).toHaveValue("hello")
  await expect(menu.getByRole("option").first()).toContainText("hello")
  await page.screenshot({ path: "test-results/29-banda-menu-route.png" })

  // A settings route opens the settings Pane there, under the menu.
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  banda("menu", "settings.appearance")
  await expect(
    page
      .getByRole("region", { name: "Settings", exact: true })
      .getByRole("heading", { name: "Appearance" })
  ).toBeVisible()
})

test("Add Project adds a folder on disk from the Banda menu, and one banda project add made shows at once (ADR 0127)", async () => {
  window = await startWindow()
  const { page, dir, banda } = window
  await draftTask(window)
  const work = join(dir, "work")
  for (const folder of ["app", "api", "cli"])
    mkdirSync(join(work, folder), { recursive: true })
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  // The Banda menu's "Add Project"; "Local folder" starts the path at ~ and
  // lists the folders that fit what is typed.
  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await expect(search).toHaveValue("~/")
  await search.fill(`${work}/ap`)
  await expect(menu.getByRole("option").first()).toContainText("Create & Add")
  await expect(menu.getByRole("option", { name: "api" })).toBeVisible()
  await page.screenshot({ path: "test-results/30-add-project-folder.png" })
  await menu.getByRole("option", { name: "app" }).click()
  await expect(search).toHaveValue(`${work}/app/`)
  await expect(menu.getByRole("option").first()).toHaveText(/^Add/)

  // Enter adds it, and its new Thread opens.
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByRole("button", { name: "Project: app" })).toBeVisible()

  // A Project added from a terminal shows as the engine says so (ADR
  // 0127): the window is not brought to the front for it.
  banda("project", "add", join(work, "cli"))
  await bandaMenu(page)
  await search.fill("cli")
  await expect(menu.getByRole("group", { name: "Projects" })).toContainText(
    "cli"
  )
})

test("Add Project asks in the menu whether to trust a folder that looks foreign, Not yet puts its card off, and its settings change it later", async () => {
  window = await startWindow()
  const { page, dir, banda } = window
  await draftTask(window)
  const widget = join(dir, "work", "widget")
  mkdirSync(join(widget, ".claude"), { recursive: true })
  writeFileSync(join(widget, ".mcp.json"), "{}\n")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  const listed = (name: string) =>
    (
      JSON.parse(banda("call", "projects.list")) as {
        ok: { name: string; trusted: boolean; trust_said?: boolean }[]
      }
    ).ok.find((one) => one.name === name)
  const trusted = () => listed("widget")?.trusted
  /** The settings at the Project `name`, by their route. */
  const projectSettings = async (name: string) => {
    banda("menu", "settings.projects")
    const pane = page.getByRole("main").filter({ hasText: "Settings" })
    const picker = pane.getByRole("combobox", { name: "Project" })
    await picker.click()
    await page
      .getByRole("option", { name: new RegExp(`(^| )${name}$`) })
      .click()
    await expect(picker).toContainText(name)
    return pane
  }

  // Add on a folder that holds what a Harness loads asks first, in the
  // menu: what waits, Not yet then Trust, and isolation greyed for now.
  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await search.fill(`${widget}/`)
  await expect(menu.getByRole("option").first()).toHaveText(/^Add/)
  await search.press("Enter")
  await expect(
    menu.getByRole("heading", { name: "Code you didn't write?" })
  ).toBeVisible()
  await expect(menu.getByRole("status")).toHaveText(
    "It has .claude/ and .mcp.json"
  )
  await expect(menu.getByRole("list", { name: "What waits" })).toContainText(
    ".mcp.json"
  )
  await expect(menu.getByRole("option", { selected: true })).toContainText(
    "Not yet"
  )
  await expect(
    menu.getByRole("switch", { name: "Run it isolated" })
  ).toBeDisabled()
  // Trust gives its Agents the Person's GitHub token and ssh-agent too
  // (ADR 0083).
  await expect(menu.getByRole("option", { name: /^Trust/ })).toContainText(
    "Its Agents also get your GitHub token and ssh-agent."
  )
  await page.screenshot({ path: "test-results/31-add-project-trust.png" })
  // ⌫ goes back to the path as it was typed, and Add asks again.
  await search.press("Backspace")
  await expect(search).toHaveValue(`${widget}/`)
  await search.press("Enter")
  await expect(menu.getByRole("option", { name: /^Trust/ })).toBeVisible()

  // Enter takes Not yet: the Project is added, not trusted, and its sign
  // wears the corner.
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(
    page.getByRole("button", { name: "Project: widget" })
  ).toBeVisible()
  expect(trusted()).toBe(false)
  await expect(page.locator("[data-untrusted]").first()).toBeVisible()

  // A Project not trusted is no card in Your turn (ADR 0098, decision 16,
  // as amended 2026-12-17; #4008). Its settings trust it, on a card that
  // says what trust gives, a line each, and keeps Cancel.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar.locator("[data-project-card]")).toHaveCount(0)
  const settings = await projectSettings("widget")
  await settings.getByRole("button", { name: "Trust…" }).click()
  const card = page.getByRole("dialog", { name: "Trust widget?" })
  await expect(card).toContainText(".claude/")
  await expect(card).toContainText("Push and open pull requests")
  await expect(card.getByRole("button", { name: "Cancel" })).toBeVisible()
  await card.getByRole("button", { name: "Trust widget", exact: true }).click()
  await expect(card).toBeHidden()
  await expect.poll(trusted).toBe(true)
  expect(listed("widget")?.trust_said).toBe(true)
  await expect(page.locator("[data-untrusted]")).toHaveCount(0)

  // Added again, a folder that already is a Project asks nothing, and
  // keeps the trust it has.
  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await search.fill(`${widget}/`)
  await expect(menu.getByRole("option").first()).toHaveText(/^Add/)
  await search.press("Enter")
  await expect(menu).toBeHidden()
  expect(trusted()).toBe(true)

  // Its settings take the trust back, and offer it again; its card in
  // Your turn stays off.
  await projectSettings("widget")
  await expect(
    settings.getByRole("switch", { name: "Isolated" })
  ).toBeDisabled()
  await expect(settings.getByRole("button", { name: "Trust…" })).toBeHidden()
  await settings.getByRole("button", { name: "Stop trusting" }).click()
  await expect(settings.getByRole("button", { name: "Trust…" })).toBeVisible()
  await expect.poll(trusted).toBe(false)
  await expect(sidebar.locator("[data-project-card]")).toHaveCount(0)

  // A Project of the Person's own folder is trusted, as nothing marked
  // it foreign, and its Agents get the ssh-agent only once the Person says
  // they trust it, fence or none. Where no fence holds, as here, `gh`
  // reaches the GitHub token itself, so its settings say nothing of it;
  // where the fence holds, they do (the fence holding's test).
  const mine = join(dir, "work", "mine")
  mkdirSync(mine, { recursive: true })
  banda("project", "add", mine)
  expect(listed("mine")?.trusted).toBe(true)
  expect(listed("mine")?.trust_said).toBeFalsy()
  await projectSettings("mine")
  const trust = page.locator('[data-key="trust"]')
  await expect(trust).toContainText(
    "Trusted, as nothing marked it foreign: its settings, hooks and MCP servers load. Its Agents get your ssh-agent once you say you trust it."
  )
  await expect(trust).not.toContainText("GitHub")
  await trust.getByRole("button", { name: "Say you trust it…" }).click()
  const saying = page.getByRole("dialog", {
    name: "Give mine's Agents your ssh-agent?",
  })
  await expect(saying).toContainText(
    "Say you trust it, and its Agents get your ssh-agent from their next turn."
  )
  await saying.getByRole("button", { name: "Trust", exact: true }).click()
  await expect(trust).toContainText(
    "Trusted. Claude Code and Codex load its own settings, hooks and MCP servers, from their next turn. Its Agents also get your ssh-agent."
  )
  await expect.poll(() => listed("mine")?.trust_said).toBe(true)
  await expect(
    trust.getByRole("button", { name: "Stop trusting" })
  ).toBeVisible()
  await expect(
    trust.getByRole("button", { name: /Trust…|trust it…/ })
  ).toHaveCount(0)
})

test("Open in Files adds the folder picked in the system's picker, opened where the path points", async () => {
  window = await startWindow()
  const { page, dir, app } = window
  await draftTask(window)
  const work = join(dir, "work")
  const picked = join(work, "picked")
  mkdirSync(picked, { recursive: true })
  // The system's picker answers with the folder, and keeps where it opened.
  await app.evaluate(({ dialog }, folder) => {
    const at = globalThis as { pickedAt?: string }
    dialog.showOpenDialog = async (...args: unknown[]) => {
      const options = args.at(-1) as { defaultPath?: string }
      at.pickedAt = options.defaultPath
      return { canceled: false, filePaths: [folder] }
    }
  }, picked)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await search.fill(`${work}/pi`)
  await expect(menu.getByRole("option", { name: "picked" })).toBeVisible()
  await page.screenshot({ path: "test-results/31-open-in-files.png" })
  await menu.getByRole("button", { name: "Open in Files" }).click()
  await expect(menu).toBeHidden()
  await expect(
    page.getByRole("button", { name: "Project: picked" })
  ).toBeVisible()
  expect(
    await app.evaluate(() => (globalThis as { pickedAt?: string }).pickedAt)
  ).toBe(work)
})

test("a Project is pinned, named, archived and removed in its settings, as in T3 Code (ADR 0098, decision 16)", async () => {
  window = await startWindow()
  const { page, dir, banda } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName("New Task")
  const lab = join(dir, "lab")
  mkdirSync(lab)
  banda("project", "add", lab)
  // Settings, at the Projects.
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("main").filter({ hasText: "Settings" })
  await toSection(settings, "Projects")
  const picker = settings.getByRole("combobox", { name: "Project" })
  await expect(picker).toContainText("Work")
  const pin = settings.getByRole("switch", { name: "Pin Project" })
  await pin.click()
  await expect(pin).toBeChecked()

  // A new name shows in the sidebar.
  const name = settings.getByRole("textbox", { name: "Project name" })
  await name.fill("Home")
  await name.press("Enter")
  await expect(lineOf(page, "hello").getByTitle("Home")).toBeVisible()

  // Its words to its Agents are kept as the field goes (ADR 0165).
  const words = settings.getByRole("textbox", { name: "Words for its Agents" })
  await words.fill("Never push to main.")
  await picker.click()
  await page.getByRole("option", { name: "lab" }).click()
  await expect(words).toHaveValue("")
  await picker.click()
  // The sidebar has a Home too: the picker's own.
  await page.locator('[data-slot="select-item"]', { hasText: "Home" }).click()
  await expect(words).toHaveValue("Never push to main.")

  // Archived, lab stays only in the settings, where it can come back.
  await picker.click()
  await page.getByRole("option", { name: "lab" }).click()
  await settings.getByRole("button", { name: "Archive" }).click()
  await expect(picker).toContainText("lab (archived)")
  await expect(
    settings.getByRole("button", { name: "Unarchive" })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/33-project-settings.png" })

  // Remove asks first, then the Project goes and its folder stays.
  await settings.getByRole("button", { name: "Remove Project" }).click()
  const ask = page.getByRole("dialog", {
    name: 'Remove Project "lab" and delete its 0 Tasks?',
  })
  await expect(ask).toContainText(lab)
  await expect(ask).toContainText("This action cannot be undone.")
  await page.screenshot({ path: "test-results/34-remove-project.png" })
  await ask.getByRole("button", { name: "Remove Project" }).click()
  await expect(ask).toBeHidden()
  await expect(picker).toContainText("Home")
  await picker.click()
  await expect(page.getByRole("option", { name: /lab/ })).toBeHidden()
  await page.keyboard.press("Escape")
  expect(existsSync(lab)).toBe(true)
})

test("a Project whose folder is gone is a card in Your turn, and Locate folder opens it where its work is now (ADR 0098, decision 16)", async () => {
  // A Project from before, whose folder is no longer there.
  const id = "01a192e5-5e2b-76a7-931a-79a494cb1801"
  const manifest = {
    id,
    name: "old",
    folder: "/nonexistent/banda-old",
    author: { kind: "person", id: "01a192e5-416d-7657-825a-a16f9f43fba6" },
    command: "01a192e5-5e28-794a-b76c-76ef600978a9",
    created_at: 1,
  }
  window = await startWindow({
    files: { [`data/projects/${id}/project.json`]: JSON.stringify(manifest) },
  })
  const { page, dir } = window
  const moved = join(dir, "moved")
  mkdirSync(moved)
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const old = sidebar.getByRole("option", { name: "“old” is missing" })
  await expect(old).toContainText("Project /nonexistent/banda-old")

  // The bar's Mark calls for it, as its card does (#3898).
  const logo = page.getByRole("banner").locator("[data-logo]")
  await expect(logo).toHaveAccessibleName("Banda: Failed")

  // The New Task the start draws takes the keys as it comes: after the
  // click below, that would close the small Inbox (#5228).
  await expect(
    page.getByRole("region", { name: "New Task" }).getByRole("textbox")
  ).toBeFocused()

  // The bar's count says it too with the sidebar hidden, and leads to it.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()
  const count = page.getByRole("banner").getByRole("button", {
    name: "1 ask you",
    exact: true,
  })
  // It opens the small Inbox once it has heard the sidebar went, a drawing
  // after it went: pressed before, the click lands on neither (#4938).
  await expect(count).toHaveAttribute("aria-haspopup", "dialog")
  await count.click()
  await expect(
    page
      .getByRole("dialog", { name: "Inbox" })
      .getByRole("option", { name: "“old” is missing" })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/35-count-project.png" })
  await page.keyboard.press("Escape")
  await page.keyboard.press("Alt+A")

  // Its menu's first entry, Locate folder, opens "Locate
  // folder" where the folder was.
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  await old.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Locate folder" }).click()
  await expect(search).toHaveValue("/nonexistent/")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // So does its card's Locate….
  await old.getByText("Locate…", { exact: true }).click()
  await expect(search).toHaveValue("/nonexistent/")
  await search.fill(moved)
  await expect(menu.getByRole("option").first()).toHaveText(/^Locate/)
  await page.screenshot({ path: "test-results/35-locate-folder.png" })
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByRole("button", { name: "Project: old" })).toBeVisible()
  await expect(logo).toHaveAccessibleName("Banda")
  // Found, its card goes, and the list is drawn as it is once the pointer
  // is off it (ADR 0098, decision 6).
  await leaveSidebar(page)
  await expect(old).toHaveCount(0)
})

test("text selected in a reply is quoted in the composer, a line apart from what is written after it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("quote me please")
  await composer.press("Enter")
  const reply = thread.getByText("You said: quote me please")
  await expect(reply).toBeVisible()

  // The button shows once text in one reply is selected.
  const quote = thread.getByRole("button", { name: "Quote", exact: true })
  await expect(quote).toBeHidden()
  await reply.evaluate((element) => {
    const text = element.firstChild!
    const range = document.createRange()
    range.setStart(text, "You said: ".length)
    range.setEnd(text, "You said: quote me".length)
    document.getSelection()!.removeAllRanges()
    document.getSelection()!.addRange(range)
  })
  await expect(quote).toBeVisible()
  await page.screenshot({ path: "test-results/quote-button.png" })
  await quote.click()
  await expect(quote).toBeHidden()
  await expect(composer.locator("blockquote")).toHaveText("quote me")
  await expect(composer).toBeFocused()

  // What is written after it is a paragraph of its own.
  await page.keyboard.type("why?")
  const drafts = () =>
    page.evaluate(() =>
      Object.keys(localStorage)
        .filter((key) => key.startsWith("banda.agents.draft."))
        .map((key) => localStorage.getItem(key))
    )
  await expect.poll(drafts).toEqual(["> quote me\n\nwhy?"])
  await composer.press("Enter")
  // The message goes with its quote as markdown.
  await expect.poll(sent(thread, "why?")).toBe("> quote me\n\nwhy?")
})

test("a reply forks its Thread, as in T3 Code: the fork opens in its Pane and names the Thread it came from", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("remember apples")
  await composer.press("Enter")
  const reply = thread.getByText("I will remember apples.")
  await expect(reply).toBeVisible()
  await composer.fill("remember pears")
  await composer.press("Enter")
  await expect(thread.getByText("I will remember pears.")).toBeVisible()

  // The first reply forks at the end of its turn; its button shows by
  // Copy on hover or focus.
  const fork = thread
    .getByRole("button", { name: "Fork from this response" })
    .first()
  await expect(fork).toBeEnabled()
  await fork.focus()
  await page.screenshot({ path: "test-results/fork-button.png" })
  await fork.click()
  const forked = page.getByRole("region", { name: "remember apples fork" })
  await expect(forked.getByText("I will remember apples.")).toBeVisible()
  await expect(forked.getByText("I will remember pears.")).toBeHidden()
  const from = forked.getByRole("button", {
    name: "Forked from remember apples",
  })
  await expect(from).toBeVisible()
  await page.screenshot({ path: "test-results/forked.png" })

  // Its Agent knows only what came before the fork.
  const box = forked.getByRole("textbox")
  await box.fill("what do you remember")
  await box.press("Enter")
  await expect(forked.getByText("I remember: apples.")).toBeVisible()

  // The line opens the Thread it was forked from.
  await from.click()
  const source = page.getByRole("region", {
    name: "remember apples",
    exact: true,
  })
  await expect(source).toHaveAttribute("data-focused", "true")
})

test("Edit from here takes the Thread back to before a message, as in T3 Code, and the message goes back to the composer", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("remember apples")
  await composer.press("Enter")
  await expect(thread.getByText("I will remember apples.")).toBeVisible()
  await composer.fill("remember pears")
  await composer.press("Enter")
  const pears = thread.getByText("I will remember pears.")
  await expect(pears).toBeVisible()

  // The pencil shows by Copy on hover or focus, and asks first.
  const edit = thread.getByRole("button", { name: "Edit from here" }).last()
  // Enabled once its turn ended, then focused: a disabled one takes no
  // focus, and the click finds it hidden (#5133).
  await expect(edit).toBeEnabled()
  await edit.focus()
  await page.screenshot({ path: "test-results/edit-from-here.png" })
  await edit.click()
  const asking = page.getByRole("dialog", { name: "Edit from here?" })
  await expect(asking).toContainText(
    "Files the Agent changed stay as they are."
  )
  await page.screenshot({ path: "test-results/edit-from-here-asks.png" })
  await asking.getByRole("button", { name: "Edit from here" }).click()

  // The message and what came after it leave; its text is in the box.
  await expect(pears).toBeHidden()
  // Only the composer has its text now.
  await expect(thread.getByText("remember pears", { exact: true })).toHaveCount(
    1
  )
  await expect(composer).toHaveText("remember pears")
  await expect(composer).toBeFocused()
  // The sidebar's row no longer says it was the latest message either.
  await expect(page.getByText("remember pears", { exact: true })).toHaveCount(1)

  // The Agent knows only what came before it.
  await composer.press("Control+a")
  await composer.press("Backspace")
  await page.keyboard.type("what do you remember")
  await composer.press("Enter")
  await expect(thread.getByText("I remember: apples.")).toBeVisible()
})

test("an Edit whose answer is lost puts the message back in the composer once the Task went back, and not where it stayed", async () => {
  window = await startWindow()
  const { page } = window
  // Each rewind is answered as one cut off on its way; with `reaches`
  // the engine runs it all the same.
  let reaches = false
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    const cut = new Set<number>()
    socket.onMessage((message) => {
      const { method, id } = JSON.parse(String(message)) as {
        method?: string
        id: number
      }
      const lost = () =>
        socket.send(
          JSON.stringify({
            type: "result",
            id,
            error: { code: "may_have_run", message: "Its answer was lost." },
          })
        )
      if (method !== "agents.rewind") return engine.send(message)
      if (!reaches) return lost()
      cut.add(id)
      engine.send(message)
      lost()
    })
    engine.onMessage((message) => {
      const { type, id } = JSON.parse(String(message)) as {
        type: string
        id?: number
      }
      if (type !== "result" || !cut.has(id!)) socket.send(message)
    })
  })
  await page.reload()
  // The Project is known here before a New Task is asked for: one asked
  // for sooner starts in No Project.
  await addWork(window)
  await page.waitForTimeout(1_000)
  const { thread, composer } = await draftTask(window)
  await composer.fill("remember pears")
  await composer.press("Enter")
  const pears = thread.getByText("I will remember pears.")
  await expect(pears).toBeVisible()
  const edit = async () => {
    const pencil = thread.getByRole("button", { name: "Edit from here" }).last()
    await expect(pencil).toBeEnabled()
    await pencil.focus()
    await pencil.click()
    await page
      .getByRole("dialog", { name: "Edit from here?" })
      .getByRole("button", { name: "Edit from here" })
      .click()
    await expect(thread.getByText("Its answer was lost.")).toBeVisible()
  }

  // It never reached the engine: the message stays in the Task alone.
  await edit()
  await composer.fill("remember plums")
  await composer.press("Enter")
  const plums = thread.getByText("I will remember plums.")
  await expect(plums).toBeVisible()
  await expect(pears).toBeVisible()
  await expect(composer).toHaveText("")

  // It did: the message is in the draft, and the keys stay where they are.
  reaches = true
  await edit()
  await expect(plums).toBeHidden()
  await expect(composer).toHaveText("remember plums")
  await expect(composer).not.toBeFocused()
})

test("a narrow window hides the sidebar, and Alt+A shows it in the card's place", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar).toBeVisible()

  const resize = async (width: number) => {
    await app.evaluate(
      ({ BrowserWindow }, width) =>
        BrowserWindow.getAllWindows()[0]?.setContentSize(width, 800),
      width
    )
    await page.setViewportSize({ width, height: 800 })
  }
  // Narrower than the sidebar and a card's least width.
  await page.screenshot({ path: "test-results/8a-wide.png" })
  await resize(700)
  await expect(sidebar).toBeHidden()
  const left = async () => (await thread.boundingBox())?.x ?? 0
  await expect.poll(left).toBeLessThan(40)
  await page.screenshot({ path: "test-results/8a-narrow-hidden.png" })

  // Alt+A shows it in the card's place, which stays where it was.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await expect.poll(left).toBeLessThan(40)
  await page.screenshot({ path: "test-results/8a-narrow.png" })
  // It fills that place, so nothing is beside it to click: Alt+A again, Esc
  // in it, or a Pane opened from it hides it.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await sidebar.getByRole("listbox").focus()
  await page.keyboard.press("Escape")
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await sidebar.getByRole("option", { name: /hello/ }).click()
  await expect(sidebar).toBeHidden()
  await expect(thread).toHaveAttribute("data-focused", "true")

  // Wide again, the sidebar is as the Person left it.
  await resize(1280)
  await expect(sidebar).toBeVisible()
  await expect.poll(left).toBeGreaterThan(200)
})

test("the sidebar over the card goes once it opened a menu, a Task or the settings", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]?.setContentSize(700, 800)
  )
  await page.setViewportSize({ width: 700, height: 800 })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar).toBeHidden()
  const over = async () => {
    await page.keyboard.press("Alt+A")
    await expect(sidebar).toBeVisible()
  }
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  // Esc closes the menu, whose opener went with the sidebar: the Thread's
  // message has the keys at once, as it took them when the sidebar went
  // (#4823), and Alt+A works as the menu fades, with no click first (#946).
  const shut = async () => {
    await page.keyboard.press("Escape")
    await expect(composer).toBeFocused()
    await over()
    await expect(menu).toBeHidden()
  }

  // Its list's / opens the Banda menu, the one search (ADR 0098, decision
  // 17, as Roma amended it on 2026-11-12).
  await over()
  await sidebar.getByRole("listbox").focus()
  await page.keyboard.press("/")
  await expect(menu).toBeVisible()
  await expect(sidebar).toBeHidden()
  await shut()

  // A card: its Thread, in focus.
  await sidebar.getByRole("option", { name: /hello/ }).click()
  await expect(sidebar).toBeHidden()
  await expect(thread).toHaveAttribute("data-focused", "true")

  // The gear: the settings.
  await over()
  await sidebar.getByRole("button", { name: "Settings" }).click()
  await expect(sidebar).toBeHidden()
  await expect(
    page.getByRole("region", { name: "Settings", exact: true })
  ).toBeVisible()
})

test("with no Pane in focus, the window's keys work as the Banda menu fades", async () => {
  window = await startWindow()
  const { page } = window
  // Nothing open: no Pane's tile takes the focus as the menu closes.
  await addWork(window)
  await expect(page.getByText("Nothing open")).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()

  // The menu's fade, a tenth of a second, held until let go: Base UI keeps
  // a closing dialog until its animation ends.
  const hold = await page.addStyleTag({
    content:
      "[data-slot=dialog-content][data-closed] { animation-duration: 600s !important }",
  })
  const holding = (on: boolean) =>
    hold.evaluate((style, on) => {
      ;(style as HTMLStyleElement).disabled = !on
    }, on)
  const fading = page.locator("[role=dialog][data-closed]")
  // Alt+Space opens the menu, the sidebar hidden.
  const search = async () => {
    await expect(sidebar).toBeHidden()
    await holding(true)
    await page.keyboard.press("Alt+Space")
    await expect(
      page.getByRole("dialog", { name: "Banda menu" }).getByRole("combobox")
    ).toBeFocused()
  }
  // Esc closes it, and it fades. The focus is in it still, or back in
  // what the window shows with nothing open, which is no Pane's tile: the
  // keys work either way.
  const shut = async () => {
    await page.keyboard.press("Escape")
    await expect(fading).toHaveCount(1)
  }
  const letGo = async () => {
    await holding(false)
    await expect(fading).toHaveCount(0)
  }
  // The page's requestAnimationFrame callbacks held until let go, as a
  // busy runner's come late after the keys. Only those: the page still
  // paints, and its CSS animations run. A frame asked for before the hold
  // runs first: Base UI asks for one frame for all its parts, and would
  // add a later ask to it. Let go, the held callbacks run in one frame and
  // the check after sees what they did: a refocus asked for a frame later
  // still, which Base UI does not do, would pass it.
  const holdFrames = () =>
    page.evaluateHandle(async () => {
      const request = requestAnimationFrame.bind(globalThis)
      const cancel = cancelAnimationFrame.bind(globalThis)
      const held = new Map<number, FrameRequestCallback>()
      let last = 0
      Object.assign(globalThis, {
        requestAnimationFrame: (callback: FrameRequestCallback) => {
          held.set(--last, callback)
          return last
        },
        cancelAnimationFrame: (id: number) => held.delete(id) || cancel(id),
      })
      await new Promise((ran) => request(ran))
      return () =>
        new Promise<void>((ran) => {
          Object.assign(globalThis, {
            requestAnimationFrame: request,
            cancelAnimationFrame: cancel,
          })
          request((now) => {
            for (const callback of held.values()) callback(now)
            ran()
          })
        })
    })

  // Alt+A shows the sidebar while the menu fades (#1065).
  await search()
  await shut()
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await expect(fading).toHaveCount(1)
  await letGo()
  await page.keyboard.press("Alt+A")

  // Alt+O opens the overview the same way, and the overview keeps the
  // focus, though the next frame's callbacks run only after Alt+O: Base
  // UI would give the fading menu the focus once more a frame after it
  // closed.
  await search()
  const frames = await holdFrames()
  await shut()
  await page.keyboard.press("Alt+KeyO")
  const overview = page.locator("[data-overview] input")
  await expect(overview).toBeFocused()
  await frames.evaluate((letFramesGo) => letFramesGo())
  await expect(overview).toBeFocused()
  await expect(fading).toHaveCount(1)
  await letGo()
})

test("the sidebar marks the row in focus, and after a row's click Alt+Enter starts where it stands", async () => {
  window = await startWindow()
  const { page } = window
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const focused = page
    .getByRole("region", { name: "New Task" })
    .and(page.locator('[data-focused="true"]'))
  // A new Thread in its Project, in focus; then the pointer
  // leaves the sidebar, whose rows held still under it (ADR 0065,
  // decision 8), and what came meanwhile moves in.
  const startsIn = async (project: string) => {
    await expect(
      focused.getByRole("button", { name: `Project: ${project}` })
    ).toBeVisible()
    await leaveSidebar(page)
  }
  // A Task in Work, then one in No Project.
  const { composer: work } = await draftTask(window)
  await work.fill("hello")
  await work.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  const { composer: box } = await scratchTask(window)
  await box.fill("scratch hello")
  await box.press("Enter")
  await expect(page.getByText("You said: scratch hello")).toBeVisible()
  await leaveSidebar(page)

  // The row of the Thread in focus is marked, and only while it is.
  const scratch = sidebar.getByRole("option", { name: /scratch hello/ })
  const hello = sidebar
    .getByRole("option", { name: /hello/ })
    .filter({ hasNotText: "scratch" })
  await expect(scratch).toHaveAttribute("aria-current", "true")
  await expect(hello).not.toHaveAttribute("aria-current")
  await hello.click()
  await expect(hello).toHaveAttribute("aria-current", "true")
  await expect(scratch).not.toHaveAttribute("aria-current")
  await scratch.click()
  await expect(scratch).toHaveAttribute("aria-current", "true")
  await expect(hello).not.toHaveAttribute("aria-current")

  // Alt+Enter starts where the Person is (ADR 0102): after the Task of
  // no Project, in No Project; after the Task of Work, in Work. The sidebar starts none itself (ADR 0098, decision
  // 19, as Roma amended it on 2026-11-12).
  await page.keyboard.press("Alt+Enter")
  await startsIn("No Project")
  await expect(scratch).not.toHaveAttribute("aria-current")
  await hello.click()
  await page.keyboard.press("Alt+Enter")
  await startsIn("Work")
  await expect(sidebar.getByRole("button", { name: /^New Task/ })).toHaveCount(
    0
  )
})

test("the sidebar's edge drags its width, which the card follows and the window keeps", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const edge = page.getByRole("separator", { name: "Sidebar width" })
  const width = async () => (await sidebar.boundingBox())?.width ?? 0
  const left = async () => (await thread.boundingBox())?.x ?? 0
  const drag = async (by: number, keep = true) => {
    const box = await edge.boundingBox()
    if (!box) throw new Error("no edge")
    const x = box.x + box.width / 2
    const y = box.y + box.height / 2
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + by, y, { steps: 8 })
    if (!keep) await page.keyboard.press("Escape")
    await page.mouse.up()
  }
  await expect.poll(width).toBe(256)
  const before = await left()

  // 100 pixels wider: the sidebar is, and the card starts past it.
  await drag(100)
  await expect.poll(width).toBe(356)
  await expect.poll(left).toBe(before + 100)
  await page.screenshot({ path: "test-results/8a-sidebar-wider.png" })
  // Esc while dragging puts it back as it was.
  await drag(-60, false)
  await expect.poll(width).toBe(356)
  // The window keeps it.
  await page.reload()
  await expect.poll(width).toBe(356)

  // Dragged past the narrowest, letting go hides it; Alt+A brings it
  // back as wide as it was.
  await drag(-300)
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await expect.poll(width).toBe(356)

  // A double-click puts 16rem back, and the keys size it a rem a time.
  await edge.dblclick()
  await expect.poll(width).toBe(256)
  await edge.focus()
  // A press without a drag must not undo the width kept by a key (#5054).
  await edge.hover()
  await page.mouse.down()
  await page.keyboard.press("ArrowRight")
  await expect.poll(width).toBe(272)
  await page.mouse.up()
  await expect.poll(width).toBe(272)

  // Its foot, icons with no words beside them: the gear and the view
  // (ADR 0098, decision 21). The key sheet, the theme and Add Project
  // are the Banda menu's (sidebar-foot.spec.ts).
  await expect(sidebar.getByRole("button", { name: "Settings" })).toBeVisible()
  await expect(
    sidebar.getByRole("button", { name: "View", exact: true })
  ).toBeVisible()
  for (const gone of ["Every action and its key", /^Theme/, "Add Project"])
    await expect(sidebar.getByRole("button", { name: gone })).toHaveCount(0)
  await page.screenshot({ path: "test-results/8a-sidebar-foot.png" })
})

test("Alt+` drops the drawer: a Task over the card that stays as it was, and its pin puts it in the card", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const mine = page
    .getByRole("region", { name: "hello" })
    .getByRole("textbox", { name: "Message to Fake AI" })

  const drawer = page.getByRole("dialog", { name: "Drawer" })
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  const ask = drawer.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(ask).toBeFocused()
  await ask.fill("quick one")
  await ask.press("Enter")
  await expect(drawer.getByText("You said: quick one")).toBeVisible()
  // Its header is a Thread's, as in the card: Threads' Mark in the icon's
  // place, its Project, and its title, which opens the Thread menu.
  await expect
    .poll(() => headerShows(drawer))
    .toEqual(["mark", "project", "quick one", "buttons"])
  await expect(
    drawer
      .locator("header")
      .first()
      .getByRole("button", { name: "quick one", exact: true })
  ).toHaveAttribute("aria-haspopup", "menu")
  await page.screenshot({ path: "test-results/8b-drawer.png" })

  // Esc lifts it, and the focus goes back to the card.
  await page.keyboard.press("Escape")
  await expect(drawer).not.toHaveAttribute("data-drawer")
  await expect(mine).toBeFocused()
  // Dropped again, it is as it was.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await expect(drawer.getByText("You said: quick one")).toBeVisible()
  // The key lifts it too.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).not.toHaveAttribute("data-drawer")

  // Its pin puts it in the card; the next drop is a new Thread.
  await page.keyboard.press("Alt+Backquote")
  await drawer.getByRole("button", { name: "Pin" }).click()
  await expect(drawer).toBeHidden()
  const pinned = page.getByRole("region", { name: "quick one" })
  await expect(pinned.getByText("You said: quick one")).toBeVisible()
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await expect(drawer.getByText("You said: quick one")).toBeHidden()
})

test("the drawer's New Thread changes Project in the drawer, and the card under it stays as it was, its terminal running", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  const brand = join(dir, "root", "Brand")
  mkdirSync(brand)
  window.banda("project", "add", brand)
  await openNew(page, "Terminal")
  const terminal = terminalTile(page)
  const screen = terminal.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("echo $$ > shell.pid")
  await page.keyboard.press("Enter")
  const pid = join(dir, "root", "Work", "shell.pid")
  await expect.poll(() => read(pid)).toMatch(/^\d+\n$/)
  const shell = Number(read(pid))
  await expect(terminal).toHaveAttribute("data-focused", "true")
  const drawer = page.getByRole("dialog", { name: "Drawer" })
  // Lifted, the card is as it was, its terminal in focus and running.
  const unchanged = async () => {
    await page.keyboard.press("Alt+Backquote")
    await expect(drawer).not.toHaveAttribute("data-drawer")
    await expect(terminal).toHaveAttribute("data-focused", "true")
    await expect(screen).toHaveAttribute("data-state", "running")
    expect(running(shell)).toBe(true)
  }

  // Another Project, picked in the drawer: its draft, in home, which is
  // Work as the first Project made, is Brand's now, in the drawer.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await pickProject(drawer, "Work", "Brand")
  await expect(
    drawer.getByRole("button", { name: "Project: Brand" })
  ).toBeVisible()
  await unchanged()

  // No Project, and its first message, which makes its scratch Project:
  // the Thread stays in the drawer, and the drawer, lifted as it was
  // sent, stays lifted as the Thread comes.
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await pickProject(drawer, "Brand", "No Project")
  const ask = drawer.getByRole("textbox", { name: "Message to Fake AI" })
  await ask.fill("quick one")
  await ask.press("Enter")
  await unchanged()
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  await expect(drawer.getByText("You said: quick one")).toBeVisible()
  await unchanged()
})

test("a Pane pops out into a window of its own, its place keeps a stand-in, and closing that window brings it back", async () => {
  window = await startWindow()
  const { page, app } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const tile = page.getByRole("region", { name: "hello" })
  const popOut = async () => {
    const [popped] = await Promise.all([
      app.waitForEvent("window"),
      window!.banda("act", "pane.pop-out"),
    ])
    await popped.waitForLoadState()
    return popped
  }
  const windows = () =>
    app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().length)

  /** Sizes or closes the Pane's own window, as the Person would. */
  const inPopped = (how: "size" | "close") =>
    app.evaluate(({ BrowserWindow }, how) => {
      const popped = BrowserWindow.getAllWindows().find((one) =>
        one.webContents.getURL().includes("#pane/")
      )
      if (how === "size") popped?.setSize(640, 560)
      else popped?.close()
    }, how)

  // The same Thread, in its own window; its place keeps a stand-in.
  const popped = await popOut()
  await expect(popped.getByText("You said: hello")).toBeVisible()
  // That window is given no Items: its header has the kind's icon where
  // the main window's has the Thread's Mark, and no Mark.
  const alone = popped.getByRole("region", { name: "hello" })
  await expect(
    alone.locator("header").first().locator('[data-slot="banda-mark"]')
  ).toHaveCount(0)
  expect(await headerShows(alone)).toEqual(["", "hello", "", "buttons"])
  await expect(alone.locator("header > svg").first()).toHaveClass(
    /\blucide-message-square\b/
  )
  // Its title is plain words, with no Thread menu under it.
  await expect(alone.locator("header h2").first()).toHaveText("hello")
  await expect(
    alone.locator("header h2").first().locator('[aria-haspopup="menu"]')
  ).toHaveCount(0)
  const ask = popped.getByRole("textbox", { name: "Message to Fake AI" })
  await ask.fill("again")
  await ask.press("Enter")
  await expect(popped.getByText("You said: again")).toBeVisible()
  const standIn = tile.getByText("In its own window", { exact: true })
  await expect(standIn).toBeVisible()
  await expect(composer).toBeHidden()
  // Headless, a second window keeps no size it was made with.
  await inPopped("size")
  await page.screenshot({ path: "test-results/8c-stand-in.png" })
  await popped.screenshot({ path: "test-results/8c-popped.png" })

  // Closing its window brings it back to its place, as it is now.
  await inPopped("close")
  await expect(standIn).toBeHidden()
  await expect(tile.getByText("You said: again")).toBeVisible()
  await expect.poll(windows).toBe(1)

  // Alt+W in its window brings it back too.
  const again = await popOut()
  await expect(again.getByText("You said: again")).toBeVisible()
  const closed = again.waitForEvent("close")
  await again
    .getByRole("textbox", { name: "Message to Fake AI" })
    .press("Alt+KeyW")
    // The window goes as the key goes down, before it comes up.
    .catch(() => undefined)
  await closed
  await expect(standIn).toBeHidden()
  await expect(tile.getByText("You said: again")).toBeVisible()
  await expect.poll(windows).toBe(1)
})

test("a Pane gets a URL for any file the Person opens, served as what it is and never as a page; a reply's media stays media", async () => {
  window = await startWindow()
  const { app, dir } = window
  await draftTask(window)
  const folder = join(dir, "root", "Work")
  writeFileSync(join(folder, "page.html"), "<script>alert(1)</script>")
  writeFileSync(join(folder, "data.bin"), "bytes")
  const project = (
    JSON.parse(window.banda("call", "projects.list")) as {
      ok: { id: string; folder: string }[]
    }
  ).ok.find((one) => one.folder === folder)!
  // A Pane's URL, and a reply's, from its session's engine: a reply's
  // asks for media alone (ADR 0106, step 4c).
  const ask = async (leaf: "files" | "agents", path: string) =>
    bytesUrl(window!, project.id, path, leaf === "files" ? "file" : "media")
  const served = (url: string) =>
    app.evaluate(async ({ net }, url) => {
      const response = await net.fetch(url)
      return {
        type: response.headers.get("content-type"),
        sandbox: response.headers.get("content-security-policy"),
        text: await response.text(),
      }
    }, url)
  for (const [path, type, text] of [
    ["page.html", "text/plain; charset=utf-8", "<script>alert(1)</script>"],
    [join(folder, "data.bin"), "application/octet-stream", "bytes"],
  ]) {
    const url = await ask("files", path)
    expect(url, path).toMatch(/^app:\/\/files\//)
    expect(await served(url!), path).toEqual({
      type,
      sandbox: "default-src 'none'; sandbox",
      text,
    })
  }
  expect(await ask("files", "absent.txt")).toBeNull()
  expect(await ask("agents", "page.html")).toBeNull()
})

test("markdown renders Mermaid and math in the look's light and dark, keeping code and escaped currency as text", async () => {
  window = await startWindow({ look: 'mode = "light"\n' })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill(
    String.raw`Inline $E = mc^2$.

$$
\frac{1}{2} + \sqrt{4} = 2.5
$$

Price: \$10.

Code: \`$x$\`.

\`\`\`mermaid
flowchart LR
  A[Request] --> B[Check] --> C[Thread]
\`\`\`
`.replaceAll("\\`", "`")
  )
  await composer.press("Enter")
  const markdown = thread.locator('[data-slot="markdown"]')
  await expect(markdown.locator(".katex")).toHaveCount(2)
  await expect(markdown.locator(".katex-display")).toHaveCount(1)
  await expect(markdown.locator("annotation").first()).toHaveText("E = mc^2")
  await expect(
    markdown.locator("code").filter({ hasText: "$x$" })
  ).toBeVisible()
  await expect(
    markdown.getByText("Price: $10.", { exact: false })
  ).toBeVisible()
  const diagram = markdown
    .getByRole("img", { name: "Mermaid chart" })
    .locator("svg")
  await expect(diagram).toBeVisible()
  await expect(diagram).toContainText("Request")
  await expect(diagram).toContainText("Check")
  const light = await diagram
    .locator(".node rect")
    .first()
    .evaluate((rect) => getComputedStyle(rect).fill)
  await page.screenshot({ path: "test-results/20-diagrams-light.png" })
  writeFileSync(join(window.dir, "config/look.toml"), 'mode = "dark"\n')
  await expect(page.locator("html")).toHaveClass(/dark/)
  await expect
    .poll(() =>
      diagram
        .locator(".node rect")
        .first()
        .evaluate((rect) => getComputedStyle(rect).fill)
    )
    .not.toBe(light)
  await expect(markdown.locator(".katex")).toHaveCount(2)
  await page.screenshot({ path: "test-results/20-diagrams-dark.png" })
  expect(
    await markdown
      .locator(".katex")
      .first()
      .evaluate((el) => getComputedStyle(el).fontFamily)
  ).toContain("KaTeX_Main")
  // KaTeX's stylesheet fits the markup it drew: the exponent is smaller.
  const size = (text: string) =>
    markdown
      .locator(".katex-html")
      .first()
      .locator("span", { hasText: new RegExp(`^${text}$`) })
      .last()
      .evaluate((el) => parseFloat(getComputedStyle(el).fontSize))
  expect(await size("2")).toBeLessThan(await size("E"))
  // Larger, a diagram is a picture in Quick Look, Files' image view, not
  // a fullscreen of Streamdown's (#3636).
  await expect(
    markdown.getByRole("button", { name: "View fullscreen" })
  ).toHaveCount(0)
  await markdown.getByRole("button", { name: "Quick Look" }).last().click()
  const peek = page.locator("[data-peek]")
  await expect(peek).toHaveAttribute("aria-label", "Quick Look: Diagram")
  await expect(peek.locator('img[src^="data:image/svg+xml"]')).toBeVisible()
  await page.screenshot({ path: "test-results/20-diagram-quick-look.png" })
  await page.keyboard.press("Escape")
  await expect(peek).toBeHidden()

  // An invalid diagram remains a readable error; the Thread stays usable.
  await composer.fill("Broken diagram:\n\n```mermaid\nnotARealDiagram\n```")
  await composer.press("Enter")
  await expect(thread.getByText(/Mermaid Error:/)).toBeVisible()
  await expect(composer).toBeEditable()
})

/** A New Task of no Project, as the Person picks it on the draft, and its
 * Message box. */
async function scratchTask(window: Window) {
  const { page } = window
  await draftTask(window)
  // By its name: moved to another Project, a draft is another Pane.
  const thread = page.getByRole("region", { name: "New Task" })
  await thread.getByRole("button", { name: "Project: Work" }).click()
  await page
    .getByRole("menu")
    .getByRole("menuitemradio", { name: /^No Project/ })
    .first()
    .click()
  await expect(
    thread.getByRole("button", { name: "Project: No Project" })
  ).toBeVisible()
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  return { thread, composer }
}

test("No Project creates a folder only on the first message", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await scratchTask(window)
  expect(existsSync(join(dir, "root", "scratch"))).toBe(false)
  await composer.fill("scratch hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: scratch hello")).toBeVisible()
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toContainText("scratch hello")
  expect(existsSync(join(dir, "root", "scratch"))).toBe(true)
  // Its line says it is of no Project.
  await expect(
    lineOf(page, "scratch hello").getByTitle("No Project")
  ).toBeVisible()
})

test("a No Project Thread starts in the mode the engine gives its Harness there, not the Pane's, where no Project read it (ADR 0083)", async () => {
  // Other AI's new Threads start Auto, as agents.toml says. A No Project
  // draft shows its mode as another Project reads it, and none where
  // there is none, as here: the engine gives it.
  window = await startWindow({
    other: true,
    files: { "config/agents.toml": '[start.other]\nmode = "auto"\n' },
  })
  const { page } = window
  // With no Project the window opens Arc's first Task: closed, a New Task
  // is of none.
  await expect(page.getByRole("region", { name: "Arc" })).toBeVisible()
  window.banda("act", "pane.close")
  await expect(page.getByRole("region", { name: "Arc" })).toBeHidden()
  await page.keyboard.press("Alt+Enter")
  const draft = page.getByRole("region", { name: "New Task" })
  await expect(
    draft.getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeVisible()
  await expect(draft.getByRole("button", { name: /^Mode:/ })).toHaveCount(0)
  await draft.getByRole("button", { name: "Account: Fake AI" }).click()
  await page.getByRole("button", { name: /^Other AI/ }).click()
  const toOther = draft.getByRole("textbox", { name: "Message to Other AI" })
  await toOther.fill("which settings")
  await toOther.press("Enter")
  await expect(page.getByText(/^Mode auto, model fast/)).toBeVisible()
  await expect(page.getByRole("button", { name: "Mode: Auto" })).toBeVisible()
})

test("a mode picked in a No Project draft is the one its Thread starts in", async () => {
  window = await startWindow()
  const { page } = window
  // Its mode shows as Work reads it, once there is a Work.
  await draftTask(window)
  const draft = page.getByRole("region", { name: "New Task" })
  await draft.getByRole("button", { name: "Project: Work" }).click()
  await page
    .getByRole("menu")
    .getByRole("menuitemradio", { name: /^No Project/ })
    .first()
    .click()
  await expect(
    draft.getByRole("button", { name: "Project: No Project" })
  ).toBeVisible()
  const composer = draft.getByRole("textbox", { name: "Message to Fake AI" })
  await draft.getByRole("button", { name: "Mode: Supervised" }).click()
  await page.getByRole("menuitemradio", { name: /^Auto(?!-accept)/ }).click()
  await expect(draft.getByRole("button", { name: "Mode: Auto" })).toBeVisible()
  await composer.fill("which settings")
  await composer.press("Enter")
  await expect(page.getByText(/^Mode auto, model fast/)).toBeVisible()
})

test("No Project keeps its first attachment and message in one folder", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await scratchTask(window)
  const shot = await page.screenshot()
  await thread
    .locator('input[type="file"]')
    .setInputFiles({ name: "shot.png", mimeType: "image/png", buffer: shot })
  await expect.poll(() => existsSync(join(dir, "root", "scratch"))).toBe(true)
  await composer.fill("image from scratch")
  // Send waits for the image's upload to end; Enter before it sends
  // nothing (#3429).
  await expect(
    page
      .getByRole("region", { name: "New Task" })
      .getByRole("button", { name: "Send" })
  ).toBeEnabled()
  await composer.press("Enter")
  await openWork(page.getByRole("region", { name: "image from scratch" }))
  await expect(page.getByText("I see 1 image: image/png.")).toBeVisible()
  expect(readdirSync(join(dir, "root", "scratch"))).toHaveLength(1)
})

test("a No Project Thread becomes a Project and keeps working after its folder moves", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer: first } = await scratchTask(window)
  await first.fill("promote this")
  await first.press("Enter")
  const thread = page.getByRole("region", { name: "promote this", exact: true })
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(
    thread.getByRole("button", { name: /^Worked for/ })
  ).toBeVisible()
  const scratch = join(dir, "root", "scratch")
  const original = join(scratch, readdirSync(scratch)[0])
  writeFileSync(join(original, "notes.txt"), "keep my files")
  await page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /promote this/ })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: "Make a Project from it…" }).click()
  const dialog = page.getByRole("dialog", {
    name: "Make a Project from this Task",
  })
  await dialog.getByLabel("Name", { exact: true }).fill("Promoted")
  await dialog
    .getByRole("button", { name: "Make Project", exact: true })
    .click()
  await expect(dialog).toBeHidden()
  expect(existsSync(original)).toBe(false)
  expect(readFileSync(join(dir, "root", "Promoted", "notes.txt"), "utf8")).toBe(
    "keep my files"
  )
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toContainText("promote this")
  await composer.fill("after moving")
  await composer.press("Enter")
  await expect(thread.getByText("You said: after moving")).toBeVisible()
})

test("promotion can keep the folder where it is", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await scratchTask(window)
  await composer.fill("keep here")
  await composer.press("Enter")
  await expect(page.getByRole("button", { name: /^Worked for/ })).toBeVisible()
  const scratch = join(dir, "root", "scratch")
  const original = join(scratch, readdirSync(scratch)[0])
  await page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /keep here/ })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: "Make a Project from it…" }).click()
  const dialog = page.getByRole("dialog", {
    name: "Make a Project from this Task",
  })
  await dialog.getByLabel("Name", { exact: true }).fill("Kept")
  await dialog.getByRole("radio", { name: /Keep it where it is/ }).check()
  await dialog
    .getByRole("button", { name: "Make Project", exact: true })
    .click()
  await expect(dialog).toBeHidden()
  expect(existsSync(original)).toBe(true)
  expect(existsSync(join(dir, "root", "Kept"))).toBe(false)
})

test("moving a No Project folder waits for its Turn and terminals", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { composer } = await scratchTask(window)
  await composer.fill("please ask first")
  await composer.press("Enter")
  const thread = page.getByRole("region", {
    name: "please ask first",
    exact: true,
  })
  const question = thread.getByRole("group", { name: "Run a check" })
  await expect(question).toBeVisible()
  const row = page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /please ask first/ })
  const dialog = page.getByRole("dialog", {
    name: "Make a Project from this Task",
  })
  const openPromotion = async () => {
    await row.click({ button: "right" })
    await page
      .getByRole("menuitem", { name: "Make a Project from it…" })
      .click()
    await dialog.getByLabel("Name", { exact: true }).fill("Later")
    await dialog
      .getByRole("button", { name: "Make Project", exact: true })
      .click()
  }
  await openPromotion()
  await expect(dialog.getByRole("alert")).toContainText("Turn")
  expect(existsSync(join(dir, "root", "Later"))).toBe(false)
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click()
  await question.getByRole("button", { name: "Allow", exact: true }).click()
  await expect(
    thread.getByRole("button", { name: /^Worked for/ })
  ).toBeVisible()
  await openNew(page, "Terminal")
  const terminal = terminalTile(page)
  await expect(
    terminal.getByRole("region", { name: "Terminal screen" })
  ).toHaveAttribute("data-state", "running")
  await openPromotion()
  await expect(dialog.getByRole("alert")).toContainText("terminals")
  expect(existsSync(join(dir, "root", "Later"))).toBe(false)
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click()
  await terminal.getByRole("button", { name: /^Close / }).click()
  await openPromotion()
  await expect(dialog).toBeHidden()
  expect(existsSync(join(dir, "root", "Later"))).toBe(true)
})

test("a tool's images show under its line, enlarge on a click, and remain after a reload", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("tool images raw")
  await composer.press("Enter")
  await expect(thread.getByText("The screenshots are ready.")).toBeVisible()
  for (let pass = 0; pass < 2; pass++) {
    await openWork(thread)
    const tool = thread.getByRole("button", {
      name: "Screenshot result",
      exact: true,
    })
    const images = thread.getByRole("button", {
      name: "Quick Look An image",
      exact: true,
    })
    // The pictures show before the line is opened; its text once it is.
    await expect(images).toHaveCount(2)
    await expect(thread.getByText("Before the screenshot.")).toBeHidden()
    await tool.click()
    await expect(images).toHaveCount(2)
    await expect(thread.getByText("Before the screenshot.")).toBeVisible()
    await expect(thread.getByText("After the screenshot.")).toBeVisible()
    await expect(thread.getByText(/^Image could not be shown:/)).toBeVisible()
    await expect
      .poll(() =>
        images
          .first()
          .locator("img")
          .evaluate((img: HTMLImageElement) => img.naturalWidth)
      )
      .toBeGreaterThan(0)
    await images.first().click()
    const preview = page.getByRole("region", { name: "Quick Look: An image" })
    await expect(
      preview.getByRole("img", { name: "An image", exact: true })
    ).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(preview).toBeHidden()
    await page.screenshot({ path: `test-results/21-tool-images-${pass}.png` })
    if (pass === 0) {
      await page.reload()
      await expect(thread.getByText("The screenshots are ready.")).toBeVisible()
    }
  }
})

test("a look at the screen is a line with its picture under it, out of its turn's fold (ADR 0155, decision 5)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("look at the screen")
  await composer.press("Enter")
  await expect(thread.getByText("I looked at the screen.")).toBeVisible()
  await expect(
    thread.getByText("Looked at the screen · 2880 × 1800")
  ).toBeVisible()
  const picture = thread.getByRole("button", {
    name: "Quick Look An image",
    exact: true,
  })
  await expect(picture).toBeVisible()
  await picture.click()
  await expect(
    page.getByRole("region", { name: "Quick Look: An image" })
  ).toBeVisible()
})

test("an Agent binds Banda's keys for its Person: Alt+M fills the window with the Pane, Ctrl+Alt+H opens an address (ADR 0071)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/keys.toml")
  const { thread, composer } = await draftTask(window)
  // A session of the Thread's opens, whose Agent has Banda's commands
  // under its pass.
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  // It finds the action by words of its title, and binds it; and one
  // with what it takes, an address. They are commands of `banda`, which
  // an Agent runs seldom, and no tools (ADR 0173, decision 4).
  const found = await agentRuns(
    window,
    "keys_list",
    "--find",
    "over the whole window"
  )
  expect(found.code, found.stderr).toBe(0)
  const [fill] = JSON.parse(found.stdout)
  expect(fill.id).toBe("pane.zoom")
  const bound = await agentRuns(
    window,
    ...["keys_bind", "--key", "Alt+M", "--action", fill.id]
  )
  expect(bound.stdout).toContain("Alt+M runs")
  const address = JSON.stringify({ address: "https://example.com/banda" })
  const opens = await agentRuns(
    window,
    ...["keys_bind", "--key", "Ctrl+Alt+H", "--action", "browser.open"],
    ...["--args", address]
  )
  expect(opens.code, opens.stderr).toBe(0)
  const written = readFileSync(file, "utf8")
  expect(written).toContain('"Alt+M" = "pane.zoom"')
  expect(written).toContain('args = { address = "https://example.com/banda" }')
  // A line the look would name is refused, and the file kept.
  const refused = await agentRuns(
    window,
    ...["keys_bind", "--key", "Alt+J", "--action", "no.such"]
  )
  expect(refused.code).not.toBe(0)
  expect(refused.stderr).toContain("Banda has no action no.such")
  expect(readFileSync(file, "utf8")).toBe(written)
  // A key that acts as the Person is theirs alone to bind (ADR 0083).
  const asPerson = await agentRuns(
    window,
    ...["keys_bind", "--key", "Ctrl+Alt+J", "--action", "task.new"],
    ...["--args", JSON.stringify({ ask: "hello" })]
  )
  expect(asPerson.code).toBe(5)
  expect(asPerson.stderr).toContain("Only your Person binds")
  expect(readFileSync(file, "utf8")).toBe(written)
  // By the tool's name, `banda mcp` says which command does it now.
  const left = await agentCalls(window, "keys_bind", {
    key: "Alt+J",
    action: fill.id,
  })
  expect(left.isError).toBe(true)
  expect(left.content[0].text).toContain("run `banda keys_bind --help`")
  expect(readFileSync(file, "utf8")).toBe(written)

  // The key sheet shows Alt+M in force beside Banda's own: the window has
  // the new keys.
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  await page.keyboard.press("Alt+KeyK")
  await search.fill("over the whole window")
  await expect(
    menu.getByRole("option").first().locator("[data-slot=menu-key]")
  ).toHaveCount(2)
  await search.press("Escape")
  await expect(menu).toBeHidden()
  // As other tests do after the menu, the focus is the composer's again.
  await composer.click()

  // Each key works: the Pane fills the window and comes back, and the
  // address opens.
  await page.keyboard.press("Alt+KeyM")
  await expect(sidebarOf(page)).toBeHidden()
  await expect(thread).toBeVisible()
  await page.keyboard.press("Alt+KeyM")
  await expect(sidebarOf(page)).toBeVisible()
  await page.keyboard.press("Control+Alt+KeyH")
  // The address shows its site.
  await expect(page.getByRole("textbox", { name: "Address" })).toHaveValue(
    "example.com"
  )
})
