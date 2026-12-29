import { existsSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  agentAnswers,
  agentCalls,
  agentSays,
  cardTab,
  CHROMIUM,
  draftTask,
  git,
  lineOf,
  nextCard,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("what the Agent does by itself shows in a turn of its own", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  // The turn ends; the task it started ends later, and the Agent goes on.
  await composer.fill("background long")
  await composer.press("Enter")
  await expect(thread.getByText("Fake AI went on by itself")).toBeVisible()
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
  const draft = page.getByRole("region", { name: "New", exact: true })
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
