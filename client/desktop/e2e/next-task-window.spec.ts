/**
 * A Task in a window of its own (#4263; #2742, the second-agent mock), in
 * the new window: its Agent popped out takes its Group along, the Task's
 * card with its tabs and no sidebar or Bar, and the Window's card says
 * where it is. Its pictures are `next-task-window-*.png`, in the dark and
 * the light.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  agentSays,
  cardTask,
  GLASS,
  send,
  startWindow,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** The windows' pictures, in the light and the dark: the main one's and
 * each of its own. */
async function shoot(name: string, ...popped: Page[]) {
  const { page, dir } = window
  wallpaper(dir)
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(
      join(dir, "config/look.toml"),
      `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
    )
    for (const one of [page, ...popped]) {
      const html = expect(one.locator("html"))
      await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
    }
    // The desk's picture paints a frame after the look comes.
    await page.waitForTimeout(250)
    await page.screenshot({
      path: `test-results/next-task-window-${name}-${mode}.png`,
    })
    for (const [at, one] of popped.entries())
      await one.screenshot({
        path: `test-results/next-task-window-${name}-own${at ? at + 1 : ""}-${mode}.png`,
      })
  }
}

/** The ⋯ the foot's controls fold into under 15rem (#4538). */
const FOLDED = "Mode, account and model"

/** How the model shows in the foot of `scope`: its name whole down to
 * three characters' room, or gone with its icon in its place, never a
 * sliver (#4640). */
async function modelShows(scope: Page | Locator): Promise<string> {
  const model = scope.getByRole("button", { name: /^Model: / })
  return model.evaluate((button) => {
    const name = button.querySelector<HTMLElement>("[data-model-name]")
    const box = name?.parentElement
    if (!name || !box) return "none"
    const at = name.getBoundingClientRect()
    if (at.top > box.getBoundingClientRect().top + 1)
      return button.querySelector("[data-model-icon]") ? "icon" : "empty"
    const room = parseFloat(getComputedStyle(name).fontSize) * 1.5
    return at.width >= room ? "words" : `sliver ${at.width}`
  })
}

/** The composer's foot in `scope` keeps each part whole: each of its
 * buttons inside the composer's card and on none of the others (#4538). */
async function footWhole(scope: Page | Locator) {
  const plus = scope.getByRole("button", { name: "Add files" })
  // Its controls come with the Thread's settings, or their ⋯ (#4538).
  await expect(
    scope
      .getByRole("button", { name: /^Model: / })
      .or(scope.getByRole("button", { name: FOLDED }))
  ).toBeVisible()
  const form = plus.locator("xpath=ancestor::form[1]")
  const card = (await form.boundingBox())!
  // Every button's box at once, by its name.
  const boxes = await plus
    .locator("..")
    .getByRole("button")
    .evaluateAll((buttons) =>
      buttons.map((button) => {
        const { x, width } = button.getBoundingClientRect()
        const name = button.getAttribute("aria-label") ?? button.textContent
        return { name, x, width }
      })
    )
  for (const [i, one] of boxes.entries()) {
    expect(one.x, `${one.name} inside the card`).toBeGreaterThanOrEqual(card.x)
    expect(
      one.x + one.width,
      `${one.name} inside the card`
    ).toBeLessThanOrEqual(card.x + card.width)
    for (const other of boxes.slice(i + 1))
      expect(
        one.x + one.width <= other.x + 0.5 ||
          other.x + other.width <= one.x + 0.5,
        `${one.name} and ${other.name} apart`
      ).toBe(true)
  }
}

test("a Task's Agent in a window of its own takes its tabs along, the card says where it is, Alt+W brings it back and archiving it closes its window (#4263)", async () => {
  window = await startWindow()
  const { app, page } = window
  const { card, composer } = await cardTask(window)
  // Its context three quarters full, so the ring shows (ADR 0031) and is
  // seen to stay whole at every width, the ⋯'s too.
  await composer.fill("later")
  await composer.press("Enter")
  const ring = { name: "Context used" } as const
  await expect(card.getByRole("meter", ring)).toBeVisible()
  await page.setViewportSize({ width: 1440, height: 900 })
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Terminal", exact: true }).click()
  await expect(card.getByRole("tab", { name: "sh" })).toBeVisible()
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files" }).click()
  await expect(card.getByRole("tab", { name: "Work" })).toBeVisible()

  // The Agent goes, and its Group with it.
  await card.getByText("You said: hello").click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await popped.setViewportSize({ width: 1100, height: 760 })
  await expect(popped.getByText("You said: hello")).toBeVisible()
  const tabs = popped.getByRole("tab")
  await expect(tabs).toHaveText(["sh", "Work"])
  // No sidebar and no Bar there.
  await expect(
    popped.getByRole("complementary", { name: "Sidebar" })
  ).toHaveCount(0)
  await expect(popped.getByRole("banner")).toHaveCount(0)
  // Its tabs are its own: one picked there moves nothing here.
  await popped.getByRole("tab", { name: "sh" }).click()
  await expect(popped.getByRole("tab", { name: "sh" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
  // Here, the card says where the Task is, and draws none of its Panes.
  await expect(card.getByText(/^In its own window/).first()).toBeVisible()
  await expect(card.getByRole("tab", { name: "sh" })).toHaveCount(0)
  await shoot("own", popped)

  // Alt+W there brings it back, its tabs too.
  const closed = popped.waitForEvent("close")
  await popped.getByText("You said: hello").click()
  // The window goes as the key goes down, before it comes up.
  await popped.keyboard.press("Alt+KeyW").catch(() => undefined)
  await closed
  await expect(card.getByText(/^In its own window/)).toHaveCount(0)
  await expect(card.getByRole("tab", { name: "sh" })).toBeVisible()
  await expect(card.getByRole("tab", { name: "Work" })).toBeVisible()

  // Away again and archived, its window closes, and Undo brings the Task
  // back here, not in a window.
  await card.getByText("You said: hello").click()
  const again = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const second = await again
  await second.waitForLoadState()
  await expect(second.getByText("You said: hello")).toBeVisible()
  const ends = second.waitForEvent("close")
  // Archived from its card's menu in the list, its Group with it.
  await page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /^hello,/ })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Archive/ }).click()
  await ends
  const toast = page.getByRole("listitem").filter({ hasText: "Archived" })
  await toast.getByRole("button", { name: "Undo" }).click()
  // Back in the list here, as an Undo brings a Task back (#4249), and
  // in no window of its own.
  await expect(
    page
      .getByRole("complementary", { name: "Sidebar" })
      .getByRole("option", { name: /^hello, Open/ })
  ).toBeVisible()
  expect(app.windows()).toHaveLength(1)
})

test("in the new window a Task's Shift+Enter, and its menu's Open in a new window, open it in a window of its own; two Tasks so call in the main window's list and Bar (#4263)", async () => {
  window = await startWindow()
  const { app, page } = window
  await cardTask(window)
  await send(window, "Write the docs")
  await page.setViewportSize({ width: 1440, height: 900 })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const row = (name: RegExp) => sidebar.getByRole("option", { name })

  // Its menu offers a window of its own, where the old one offers beside.
  await row(/^Write the docs,/).click({ button: "right" })
  const menu = page.getByRole("menu", { name: "Task menu" })
  await expect(menu.getByRole("menuitem", { name: "Open beside" })).toHaveCount(
    0
  )
  await page.addStyleTag({
    content: "[data-sonner-toast] { display: none !important }",
  })
  await shoot("menu")
  const docs = app.waitForEvent("window")
  await menu.getByRole("menuitem", { name: "Open in a new window" }).click()
  const written = await docs
  await written.waitForLoadState()
  await expect(written.getByText("You said: Write the docs")).toBeVisible()

  // Shift+Enter on the row picked does the same, the list in focus.
  await row(/^hello,/).click()
  await expect(page.getByRole("region", { name: "hello" })).toBeVisible()
  await sidebar.getByRole("listbox", { name: "Tasks" }).focus()
  const hello = app.waitForEvent("window")
  await page.keyboard.press("Shift+Enter")
  const said = await hello
  await said.waitForLoadState()
  await expect(said.getByText("You said: hello")).toBeVisible()
  expect(app.windows()).toHaveLength(3)

  // What one asks calls in the main window: its row and the Bar's mark.
  const asking = written.getByRole("textbox", { name: /^Message to/ })
  await asking.fill("ask")
  await asking.press("Enter")
  await expect(
    row(/^Write the docs,/).getByRole("img", { name: "Asks you" })
  ).toBeVisible()
  await expect(
    page.getByRole("banner").getByRole("button", { name: /^Banda: Asks you/ })
  ).toBeVisible()
  // The headless screen has no room: each takes a laptop's share.
  for (const one of [written, said])
    await one.setViewportSize({ width: 900, height: 700 })
  await shoot("asks", written, said)
})

test("in a Task's own window + opens a tab there, the first from the Agent's head and the next after it (#4839)", async () => {
  window = await startWindow()
  const { app } = window
  const { card } = await cardTask(window)
  await card.getByText("You said: hello").click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const own = await going
  await own.waitForLoadState()
  await own.setViewportSize({ width: 1100, height: 760 })
  await expect(own.getByText("You said: hello")).toBeVisible()
  const tabs = own.getByRole("tab")
  const opens = async (name: string) => {
    await own.getByRole("button", { name: "Open beside the Agent" }).click()
    await own.getByRole("menuitem", { name, exact: true }).click()
  }
  await opens("Files")
  await expect(tabs).toHaveText(["Work"])
  await opens("Terminal")
  await expect(tabs).toHaveText(["Work", "sh"])
  await expect(own.getByRole("tab", { name: "sh" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
  // The Window has the Task away still, and none of them.
  await expect(card.getByText(/^In its own window/).first()).toBeVisible()
})

test("a link in a popped Task leaves the unrelated Task in the Window out of the exchange (#5010)", async () => {
  window = await startWindow()
  const { page, app } = window
  const { card, composer } = await cardTask(window, "poster")
  await expect(card.getByText("You said: poster")).toBeVisible()
  // Keep the outgoing request on screen while the answer waits its turn.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(card.getByText("Waiting.")).toBeVisible()
  const target = "Check the design"
  await agentSays(window, "send", { harness: "fake", text: target })
  const exchange = (where: Page | Locator) =>
    where.getByRole("group", { name: /^Asked / })
  await expect(
    exchange(card).getByRole("button", { name: /^Asked / })
  ).toBeVisible()
  await card.getByText("You said: poster").click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const own = await going
  // Its line opens to the way there.
  await exchange(own)
    .getByRole("button", { name: /^Asked / })
    .click()
  const link = exchange(own).getByRole("button", { name: /^Open / })
  await expect(link).toBeVisible()

  await page.bringToFront()
  await cardTask(window, "unrelated")
  const other = card.getByRole("region", { name: "unrelated", exact: true })
  await expect(other).toBeVisible()
  await link.click()
  // The target has its own card. It cannot be a tab of "unrelated".
  await expect(
    card.getByRole("region", { name: target, exact: true })
  ).toBeVisible()
  await expect(other).toBeHidden()
  await expect(card.getByRole("tab", { name: target })).toHaveCount(0)
  await expect(link).toBeVisible()
})

/** A terminal beside the Agent, which runs `sleep 300`. */
async function sleeping(window: Window, card: Locator) {
  const { page } = window
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Terminal", exact: true }).click()
  const screen = card.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("sleep 300")
  await page.keyboard.press("Enter")
  await expect(card.getByRole("tab", { name: /sleep/ })).toBeVisible()
  // The engine keeps what it ends, once its name has stood.
  await expect
    .poll(() =>
      JSON.stringify(
        JSON.parse(window.banda("call", "workspaces.list")).ok.workspaces
      )
    )
    .toContain('"ends":"sleep 300"')
}

test("in a window of its own a terminal that runs a program asks before it closes, alone by Alt+W at once and as a Task's tab by its × (#4277, #4311)", async () => {
  window = await startWindow()
  const { app, page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const asked = (one: Page) =>
    one.getByRole("dialog", { name: "Close this Pane?" })

  // Alone in its own window, Alt+W asks there: Esc keeps it, Close ends it.
  await sleeping(window, card)
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const alone = await going
  await alone.waitForLoadState()
  await alone.setViewportSize({ width: 900, height: 700 })
  // At once, before its screen there has heard what runs: as the engine
  // keeps it.
  await alone.locator("header").first().click()
  await alone.keyboard.press("Alt+KeyW")
  await expect(asked(alone)).toContainText("still runs. Closing ends it.")
  await alone.keyboard.press("Escape")
  await expect(asked(alone)).toBeHidden()
  expect(app.windows()).toHaveLength(2)
  await alone.locator("header").first().click()
  await alone.keyboard.press("Alt+KeyW")
  const closed = alone.waitForEvent("close")
  await asked(alone)
    .getByRole("button", { name: /^Close/ })
    .click()
  await closed
  await expect(card.getByRole("tab", { name: /sleep/ })).toHaveCount(0)

  // A Task's tab there asks under itself, and Close closes it.
  await sleeping(window, card)
  await card.getByText("You said: hello").click()
  const again = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const task = await again
  await task.waitForLoadState()
  await task.setViewportSize({ width: 1100, height: 760 })
  const tab = task.getByRole("tab", { name: /sleep/ })
  await expect(tab).toBeVisible()
  await task.getByRole("button", { name: /^Close sleep/ }).click()
  const ask = asked(task)
  await expect(ask).toContainText("sleep")
  // Under the tab it asks about.
  const [under, of] = [(await ask.boundingBox())!, (await tab.boundingBox())!]
  expect(under.y).toBeGreaterThan(of.y)
  expect(Math.abs(under.x - of.x)).toBeLessThan(40)
  await shoot("asks-close", task)
  await ask.getByRole("button", { name: /^Close/ }).click()
  await expect(ask).toBeHidden()
  await expect(tab).toHaveCount(0)
  await expect(task.getByText("You said: hello")).toBeVisible()
})

test("in a narrow window of its own Files' own buttons fold into one ⋯, whose rows run them, and come back as icons with room (#4524)", async () => {
  window = await startWindow()
  const { app, page } = window
  const { card, composer } = await cardTask(window)
  // Its context three quarters full, so the ring shows (ADR 0031) and is
  // seen to stay whole at every width, the ⋯'s too.
  await composer.fill("later")
  await composer.press("Enter")
  const ring = { name: "Context used" } as const
  await expect(card.getByRole("meter", ring)).toBeVisible()
  await page.setViewportSize({ width: 1440, height: 900 })
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files" }).click()
  await expect(card.getByRole("tab", { name: "Work" })).toBeVisible()
  await card.getByText("You said: hello").click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  await popped.setViewportSize({ width: 1100, height: 760 })
  await popped.getByRole("tab", { name: "Work" }).click()
  // Folded, it is out of sight and of the accessibility tree.
  const hidden = popped.locator('button[aria-label="Hidden files"]')
  const more = popped.getByRole("button", { name: "More of this Pane" })
  await expect(hidden).toBeVisible()
  await expect(more).toHaveCount(0)
  // As narrow as a window of its own may be: they fold, and ⋯ has each.
  await popped.setViewportSize({ width: 420, height: 760 })
  await expect(more).toBeVisible()
  await expect(hidden).toBeHidden()
  await shoot("header-folded", popped)
  const was = await hidden.getAttribute("aria-pressed")
  await more.click()
  const row = popped.getByRole("menuitem", { name: /^Hidden files/ })
  await expect(row).toBeVisible()
  // Each row says its key, as its button's tip does.
  await expect(row).toContainText("Ctrl+Shift+")
  await expect(popped.getByRole("menuitem", { name: /^Info/ })).toBeVisible()
  await shoot("header-more", popped)
  await row.click()
  await expect(hidden).not.toHaveAttribute("aria-pressed", was ?? "false")
  // Wide again, they are icons again.
  await popped.setViewportSize({ width: 1100, height: 760 })
  await expect(hidden).toBeVisible()
  await expect(more).toHaveCount(0)
})

test("the composer's foot keeps each part whole at 510 and 728, in a Task in a window of its own and in a New Task's draft: the words give way (#4538)", async () => {
  window = await startWindow({
    // In the box, whose look this holds (#5707).
    files: { "config/agents.toml": 'message-box = "in"\n' },
  })
  const { app, page } = window
  const { card, composer } = await cardTask(window)
  // Its context three quarters full, so the ring shows (ADR 0031) and is
  // seen to stay whole at every width, the ⋯'s too.
  await composer.fill("later")
  await composer.press("Enter")
  const ring = { name: "Context used" } as const
  await expect(card.getByRole("meter", ring)).toBeVisible()
  await page.setViewportSize({ width: 1440, height: 900 })
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files" }).click()
  await expect(card.getByRole("tab", { name: "Work" })).toBeVisible()
  await card.getByText("You said: hello").click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  const folded = popped.getByRole("button", { name: FOLDED })
  for (const width of [728, 510]) {
    await popped.setViewportSize({ width, height: 760 })
    await shoot(`composer-foot-${width}`, popped)
    await footWhole(popped)
    await expect(folded).toBeHidden()
    await expect(popped.getByRole("meter", ring)).toBeVisible()
    // Its share gives way as the foot's words do, the ring staying.
    const share = expect(
      popped
        .getByRole("meter", ring)
        .locator("xpath=following-sibling::span[1]")
    )
    await (width === 728 ? share.toBeVisible() : share.toBeHidden())
    await expect
      .poll(() => modelShows(popped))
      .toBe(width === 728 ? "words" : "icon")
  }
  // At 420, with Files beside, the Agent's column is under 15rem: Mode,
  // Account and Model fold into one ⋯ beside +, whose rows are those
  // controls, each with what is set now, and open their own menus.
  await popped.setViewportSize({ width: 420, height: 760 })
  // The fold comes as the Task's width is heard, a frame after it: the
  // foot is whole once it has.
  await expect(folded).toBeVisible()
  await footWhole(popped)
  const foot = folded.locator("xpath=ancestor::form[1]")
  await expect(foot.getByRole("button", { name: /^Model: / })).toBeHidden()
  await expect(foot.getByRole("meter", ring)).toBeVisible()
  await folded.click()
  const rows = popped
    .getByRole("dialog")
    .filter({ has: popped.getByRole("button", { name: /^Mode: / }) })
  await expect(rows.getByRole("button", { name: /^Mode: / })).toBeVisible()
  await expect(rows.getByRole("button", { name: /^Account: / })).toBeVisible()
  const model = rows.getByRole("button", { name: "Model: Fast, Medium" })
  await expect(model).toContainText("Fast · Medium")
  await shoot("composer-foot-420", popped)
  await model.click()
  await popped
    .getByRole("radiogroup", { name: "Effort" })
    .getByRole("radio", { name: "Max" })
    .click()
  await expect(
    rows.getByRole("button", { name: "Model: Fast, Max" })
  ).toContainText("Fast · Max")
  await shoot("composer-foot-420-model", popped)
  await popped.keyboard.press("Escape")
  await popped.keyboard.press("Escape")
  await expect(folded).toBeFocused()
  // A New Task's draft has the same foot.
  await page.setViewportSize({ width: 490, height: 760 })
  await page.keyboard.press("Alt+Enter")
  const draft = page.getByRole("region", { name: "New Task" })
  await expect(draft.getByRole("textbox")).toBeFocused()
  await footWhole(draft)
  await shoot("composer-foot-draft-490")
})

test("a terminal whose screen is made late takes no keys from the question before it closes (#4747)", async () => {
  window = await startWindow()
  const { app, page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  await sleeping(window, card)

  // In a window of its own its screen waits for the test, as on a slow
  // start: `asked` for what draws it, and `made` once let go.
  await app.context().addInitScript(() => {
    const load = WebAssembly.instantiate as (
      ...of: unknown[]
    ) => Promise<unknown>
    const screen = { asked: false, made: false, go: () => {} }
    const gone = new Promise<void>((go) => (screen.go = go))
    Object.assign(globalThis, { screenOf: screen })
    WebAssembly.instantiate = (async (...of: unknown[]) => {
      screen.asked = true
      await gone
      const loaded = await load(...of)
      screen.made = true
      return loaded
    }) as typeof WebAssembly.instantiate
  })
  type Held = { screenOf: { asked: boolean; made: boolean; go(): void } }
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const alone = await going
  await alone.waitForLoadState()
  await alone.locator("header").first().click()
  await alone.keyboard.press("Alt+KeyW")
  const asked = alone.getByRole("dialog", { name: "Close this Pane?" })
  const close = asked.getByRole("button", { name: /^Close/ })
  await expect(close).toBeFocused()
  const at = () =>
    alone.evaluate(() => {
      const { asked, made } = (globalThis as unknown as Held).screenOf
      return { asked, made }
    })
  await expect.poll(async () => (await at()).asked).toBe(true)
  await alone.evaluate(() => (globalThis as unknown as Held).screenOf.go())
  await expect.poll(async () => (await at()).made).toBe(true)
  await alone.waitForTimeout(300)
  await expect(close).toBeFocused()
  // Esc is the question's, and the keys are the terminal's again.
  await alone.keyboard.press("Escape")
  await expect(asked).toBeHidden()
  await expect(
    alone.getByRole("textbox", { name: "Terminal input" })
  ).toBeFocused()
})
