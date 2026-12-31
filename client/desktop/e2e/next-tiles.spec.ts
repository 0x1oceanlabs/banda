/**
 * The side panel split in two and its tabs carried (#2742, rows 39, 40,
 * 41 and 51; #3865), in the new window. Its pictures are
 * `next-tiles-*.png`, in the dark and the light.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import type { Arranged } from "@banda/contract/workspaces"
import {
  agentCalls,
  addWork,
  bandaMenu,
  cardTask,
  GLASS,
  lineOf,
  openBeside,
  passOf,
  send,
  startWindow,
  threadNamed,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** The window's picture, in the light and the dark. */
async function shoot(name: string) {
  const { page, dir } = window
  wallpaper(dir)
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(
      join(dir, "config/look.toml"),
      `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
    )
    const html = expect(page.locator("html"))
    await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
    // The desk's picture paints a frame after the look comes.
    await page.waitForTimeout(250)
    await page.screenshot({
      path: `test-results/next-tiles-${name}-${mode}.png`,
    })
  }
}

/** How wide each tab of `row` is. */
const tabWidths = (row: Locator) =>
  row
    .getByRole("tab")
    .evaluateAll((all) =>
      all.map((tab) => Math.round(tab.parentElement!.offsetWidth))
    )

/** Opens a Pane by `name` from the menu of `button`, a row's +. */
async function opens(button: Locator, name: string) {
  const item = window.page.getByRole("menuitem", { name, exact: true })
  // A terminal just opened takes the focus as it starts, which shuts a
  // menu opened before: then it is opened again.
  await expect(async () => {
    if (!(await item.isVisible())) await button.click({ timeout: 2000 })
    await item.click({ timeout: 2000 })
  }).toPass()
}

/** Opens `count` terminals beside the card's Agent, one tab each. */
async function openTerminals(card: Locator, count: number) {
  const tabs = card.locator("[data-tabs='0'] [data-carries]")
  const had = await tabs.count()
  for (let n = 1; n <= count; n++) {
    await opens(
      card.getByRole("button", { name: "Open beside the Agent" }),
      "Terminal"
    )
    await expect(tabs).toHaveCount(had + n)
  }
}

/** The middle of what `of` finds. */
const middle = async (of: Locator) => {
  const box = (await of.boundingBox())!
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

test("tabs are of one width, each with its × at its right in room of its own: shown in front, and on another under the pointer or the keys' focus, and nothing moves (#5842)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card } = await cardTask(window)
  const long = "a-name-far-too-long-for-any-tab-to-show-whole.txt"
  writeFileSync(join(dir, "root", "Work", long), "long\n")
  await page.setViewportSize({ width: 1600, height: 900 })
  await openBeside(page, "Files")
  await openBeside(page, "Terminal")
  const row = card.locator("[data-tabs='0']")
  const tabs = row.getByRole("tab")
  await expect(tabs).toHaveCount(3)
  const front = row.locator("[data-shown=true]")
  const other = row.locator("[data-carries][data-shown=false]")
  const x = (tab: Locator) => tab.getByRole("button", { name: /^Close/ })
  // Where each tab, its sign and its × stand.
  const places = () =>
    row.evaluate((element) =>
      [...element.querySelectorAll("[data-shown], button, svg")].map((part) => {
        const { x, y, width, height } = part.getBoundingClientRect()
        return [x, y, width, height].map(Math.round).join()
      })
    )
  expect(await tabWidths(row)).toEqual([160, 160, 160])
  await page.mouse.move(700, 700)
  await expect(x(front)).toHaveCSS("opacity", "1")
  await expect(x(other)).toHaveCSS("opacity", "0")
  const still = await places()
  // Headless Electron moves a pointer without hover CSS.
  const hover = await page.evaluate(() => matchMedia("(hover: hover)").matches)
  await other.hover()
  await expect(x(other)).toHaveCSS("opacity", hover ? "1" : "0")
  expect(await places()).toEqual(still)
  await page.mouse.move(700, 700)
  await front.getByRole("tab").focus()
  await page.keyboard.press("Shift+Tab")
  await expect(other.getByRole("tab")).toBeFocused()
  await expect(x(other)).toHaveCSS("opacity", "1")
  expect(await places()).toEqual(still)
  const tab = (await other.boundingBox())!
  const close = (await x(other).boundingBox())!
  expect(tab.x + tab.width - close.x - close.width).toBeCloseTo(6, 0)
  // It comes to the front, and still nothing moves.
  const came = await other.getAttribute("data-carries")
  await other.getByRole("tab").click()
  await expect(front).toHaveAttribute("data-carries", came!)
  expect(await places()).toEqual(still)
  // A long name ends before the ×.
  await front.locator("[data-tab-name]").evaluate((name, long) => {
    name.textContent = long
  }, long)
  const name = (await front.locator("[data-tab-name]").boundingBox())!
  const its = (await x(front).boundingBox())!
  expect(name.x + name.width).toBeLessThanOrEqual(its.x)
  expect(await tabWidths(row)).toEqual([160, 160, 160])
  await shoot("widths")
  await page.setViewportSize({ width: 1000, height: 900 })
  await shoot("widths-narrow")
})

test("closed by the mouse, a row's tabs keep their widths and the next × comes under the pointer, until it leaves the row; closed by a key they widen at once (#5851)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  // Room for seven tabs, none at its whole width and none out of sight.
  await page.setViewportSize({ width: 2200, height: 900 })
  await openTerminals(card, 6)
  const row = card.locator("[data-tabs='0']")
  const tabs = row.getByRole("tab")
  const widths = () => tabWidths(row)
  const width = (await widths())[0]!
  expect(width).toBeLessThan(135)
  // The × of the tab whose place is `nth` in the row.
  const x = (nth: number) =>
    row
      .locator("[data-shown]")
      .nth(nth)
      .getByRole("button", { name: /^Close/ })
  const at = (nth: number) => middle(x(nth))
  // Three in a row with the pointer still: the rest stay as wide as they
  // were, each next × where the one before was.
  const place = await at(2)
  await page.mouse.move(place.x, place.y)
  for (const left of [6, 5, 4]) {
    await page.mouse.click(place.x, place.y)
    await expect(tabs).toHaveCount(left)
    for (const now of await widths())
      expect(Math.abs(now - width)).toBeLessThanOrEqual(1)
    expect(Math.abs((await at(2)).x - place.x)).toBeLessThanOrEqual(2)
  }
  // The last of the row closed: the one before it ends where it did.
  const last = await at(3)
  await page.mouse.move(last.x, last.y)
  await page.mouse.click(last.x, last.y)
  await expect(tabs).toHaveCount(3)
  expect((await widths())[0]).toBeGreaterThan(width + 4)
  expect(Math.abs((await at(2)).x - last.x)).toBeLessThanOrEqual(2)
  // The pointer gone, they take the room there is.
  await page.mouse.move(400, 600)
  await expect.poll(widths).toEqual([160, 160, 160])

  // A window made narrower under the pointer narrows them too: none is cut.
  await openTerminals(card, 4)
  const again = await at(2)
  await page.mouse.move(again.x, again.y)
  await page.mouse.click(again.x, again.y)
  await expect(tabs).toHaveCount(6)
  const held = (await widths())[0]!
  await page.setViewportSize({ width: 2000, height: 900 })
  await expect.poll(async () => (await widths())[0]).toBeLessThanOrEqual(held)
  await page.setViewportSize({ width: 2200, height: 900 })
  // Opened and closed by the keys they take the room at once, the pointer
  // over the row or not.
  await tabs.last().click()
  await page.keyboard.press("Alt+KeyW")
  await expect(tabs).toHaveCount(5)
  await expect.poll(async () => (await widths())[0]).toBeGreaterThan(held + 4)
})

test("a tab held at the end of a row that holds more than it shows scrolls the row, and goes past the tabs that did not show (#3883)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1100, height: 800 })
  const row = card.locator("[data-tabs='0']")
  const tabs = row.locator("[data-carries]")
  const ids = () =>
    tabs.evaluateAll((all) => all.map((tab) => tab.dataset.carries))
  await openTerminals(card, 9)
  await shoot("many")
  const scrolled = () => row.evaluate((element) => element.scrollLeft)
  // They narrowed together, as far as they do, and the one in front is in
  // sight.
  expect(await tabWidths(row)).toEqual(Array(10).fill(112))
  await expect(tabs.last()).toBeInViewport({ ratio: 0.9 })
  expect(await scrolled()).toBeGreaterThan(0)
  // And as the panel gets narrower under it.
  await page.setViewportSize({ width: 1000, height: 800 })
  await expect(tabs.last()).toBeInViewport({ ratio: 0.9 })
  await page.setViewportSize({ width: 1100, height: 800 })
  await expect(tabs.last()).toBeInViewport({ ratio: 0.9 })
  // The details' tab, before them all, is out of sight: their key brings
  // it in sight, and so does scrolling.
  const details = row.locator("[data-details-tab]")
  await expect(details).not.toBeInViewport()
  await page.keyboard.press("Alt+ArrowLeft")
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(details).toHaveAttribute("aria-selected", "true")
  await expect(details).toBeInViewport({ ratio: 0.9 })
  // Again hides them, their tab with them (#5717); once more, they are
  // back in front, and a Pane's tab picked puts them behind it.
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(details).toHaveCount(0)
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(details).toHaveAttribute("aria-selected", "true")
  await tabs.last().getByRole("tab").click()
  await expect(details).toHaveAttribute("aria-selected", "false")
  await expect(tabs.last()).toBeInViewport({ ratio: 0.9 })
  await row.hover()
  await page.mouse.wheel(-5000, 0)
  await expect(details).toBeInViewport({ ratio: 0.9 })
  await details.click()
  await expect(details).toHaveAttribute("aria-selected", "true")
  await tabs.last().getByRole("tab").click()
  await row.evaluate((element) => (element.scrollLeft = 0))
  const before = await ids()
  const first = (await tabs.first().boundingBox())!
  const box = (await row.boundingBox())!
  await page.mouse.move(first.x + first.width / 2, first.y + 14)
  await page.mouse.down()
  // Held still there: the row goes on by itself.
  await page.mouse.move(box.x + box.width - 4, first.y + 14, { steps: 8 })
  await expect.poll(scrolled).toBeGreaterThan(0)
  const end = await row.evaluate((el) => el.scrollWidth - el.clientWidth)
  await expect.poll(scrolled).toBeGreaterThanOrEqual(end - 1)
  await shoot("scrolled")
  // Put back, the row is where it was; over the Pane below it stays still.
  await page.keyboard.press("Escape")
  await page.mouse.up()
  await expect.poll(scrolled).toBe(0)
  expect(await ids()).toEqual(before)
  await page.mouse.move(first.x + first.width / 2, first.y + 14)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width - 4, first.y + 200, { steps: 8 })
  await page.waitForTimeout(300)
  expect(await scrolled()).toBe(0)
  await page.mouse.move(box.x + box.width - 4, first.y + 14, { steps: 8 })
  await expect.poll(scrolled).toBeGreaterThanOrEqual(end - 1)
  await page.mouse.up()
  await expect.poll(ids).toEqual([...before.slice(1), before[0]])
})

test("a tab is carried along its row, below to split the panel, and up again; each tile has its own tabs, its + opens there, and the last lower tab closed leaves one (#3865)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card, composer } = await cardTask(window)
  for (const name of ["one.txt", "two.txt"])
    writeFileSync(join(dir, "root", "Work", name), `${name}\n`)
  await page.setViewportSize({ width: 1440, height: 900 })
  const upper = card.locator("[data-tabs='0']")
  const lower = card.locator("[data-tabs='1']")
  const tab = (row: Locator, name: string) =>
    row.getByRole("tab", { name, exact: true })
  const names = (row: Locator) => row.locator("[data-carries]").allInnerTexts()
  const plus = card.getByRole("button", { name: "Open beside the Agent" })
  await opens(plus, "Files")
  await expect.poll(() => names(upper)).toEqual(["Work"])
  await opens(plus, "Terminal")
  await opens(plus, "Browser")
  await expect.poll(() => names(upper)).toHaveLength(3)
  // The terminal's tab takes its program's name as it starts.
  await expect.poll(() => names(upper)).not.toContain("Terminal")
  const [files, shell, web] = await names(upper)

  /** Takes a tab by its middle to where `at` says; let go by the test. */
  const carry = async (from: Locator, at: { x: number; y: number }) => {
    const box = (await from.boundingBox())!
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.mouse.down()
    await page.mouse.move(at.x, at.y, { steps: 8 })
  }
  // Along its row: past the next one's middle it takes its place.
  const next = (await tab(upper, shell).boundingBox())!
  await carry(tab(upper, files), { x: next.x + next.width, y: next.y + 8 })
  await expect(card.locator("[data-cell]")).toHaveCount(1)
  // The place below shows from the first move.
  await expect(card.getByText("Drop here: below")).toBeVisible()
  await shoot("along")
  await page.mouse.up()
  await expect.poll(() => names(upper)).toEqual([shell, files, web])
  await expect(page.locator("[data-carried]")).toHaveCount(0)

  // Esc puts it back, and a press that does not move is a click.
  const floor = (await card.boundingBox())!
  const below = { x: floor.x + floor.width - 200, y: floor.y + 700 }
  await tab(upper, shell).click()
  await expect(tab(upper, shell)).toHaveAttribute("aria-selected", "true")
  await carry(tab(upper, web), below)
  await expect(card.locator("[data-splits=over]")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(page.locator("[data-carried]")).toHaveCount(0)
  await page.mouse.up()
  await expect(lower).toHaveCount(0)
  // The release picked nothing.
  await expect(tab(upper, shell)).toHaveAttribute("aria-selected", "true")
  await expect.poll(() => names(upper)).toEqual([shell, files, web])
  await tab(upper, files).click()
  await expect(tab(upper, files)).toHaveAttribute("aria-selected", "true")

  // Below it is a tile of its own, in front there.
  await carry(tab(upper, files), below)
  await shoot("below")
  await page.mouse.up()
  await expect.poll(() => names(lower)).toEqual([files])
  await expect.poll(() => names(upper)).toEqual([shell, web])
  await expect(tab(lower, files)).toHaveAttribute("aria-selected", "true")
  await expect(card.getByRole("region", { name: files })).toBeVisible()
  await shoot("split")
  // The engine keeps it: the page built anew draws the two.
  await page.reload()
  await expect.poll(() => names(lower)).toEqual([files])

  // Alt and the arrows: between the Agent and the tab in front, and by
  // the tabs of both tiles in their order (#3927).
  const inFocus = card.locator('section[data-tile][data-focused="true"]')
  const agent = inFocus.getByRole("textbox", { name: "Message" })
  await composer.click()
  await expect(agent).toBeVisible()
  await page.keyboard.press("Alt+ArrowRight")
  await expect(agent).toHaveCount(0)
  await tab(upper, shell).click()
  await page.keyboard.press("Alt+ArrowDown")
  await expect(tab(upper, web)).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Alt+ArrowDown")
  await expect(
    inFocus.and(card.getByRole("region", { name: files }))
  ).toBeVisible()
  await page.keyboard.press("Alt+ArrowUp")
  await page.keyboard.press("Alt+ArrowUp")
  await expect(tab(upper, shell)).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(agent).toBeVisible()
  // At the end it stays there.
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(agent).toBeVisible()
  // Over the overview the arrows are its own, and the card under it stays.
  await page.keyboard.press("Alt+KeyO")
  const overview = page.locator("[data-overview]")
  await expect(overview).toBeVisible()
  // It comes after the pages' layer, as every cover does, so no page lies
  // over it (#4418).
  const after = await overview.evaluate((cover) => {
    const layer = document.querySelector("[data-pane-layer]")!
    return !!(
      layer.compareDocumentPosition(cover) & Node.DOCUMENT_POSITION_FOLLOWING
    )
  })
  expect(after).toBe(true)
  await page.keyboard.press("Alt+ArrowRight")
  await page.keyboard.press("Escape")
  await expect(overview).toHaveCount(0)
  await expect(agent).toBeVisible()

  // The lower one's + opens in it, and a tab goes up and down by hand.
  await opens(plus.nth(1), "Terminal")
  await expect.poll(() => names(lower)).toHaveLength(2)
  await expect.poll(() => names(lower)).not.toContain("Terminal")
  await carry(tab(upper, web), await middle(tab(lower, files)))
  await page.mouse.up()
  await expect.poll(() => names(lower)).toHaveLength(3)
  expect(await names(upper)).toEqual([shell])
  await carry(tab(lower, web), await middle(tab(upper, shell)))
  await page.mouse.up()
  await expect.poll(() => names(upper)).toHaveLength(2)

  // The panel whole stays whole as the focus goes between its tiles.
  await card
    .getByRole("button", { name: "The side panel over the card" })
    .click()
  await tab(lower, files).click()
  await tab(upper, web).click()
  await expect(
    card.getByRole("button", { name: "Back beside the Agent" })
  ).toBeVisible()
  await card.getByRole("button", { name: "Back beside the Agent" }).click()

  // The last of the lower closed, the panel is one again.
  for (const name of await names(lower)) {
    await tab(lower, name).click({ button: "middle" })
  }
  await expect(lower).toHaveCount(0)

  // Over the whole card too, the place below takes no room from the Pane.
  await card
    .getByRole("button", { name: "The side panel over the card" })
    .click()
  await tab(upper, web).click()
  const pane = card.getByRole("region", { name: web })
  const stood = await pane.boundingBox()
  await carry(tab(upper, web), await middle(pane))
  await expect(card.getByText("Drop here: below")).toBeVisible()
  expect(await pane.boundingBox()).toEqual(stood)
  await page.keyboard.press("Escape")
  await page.mouse.up()
})

test("a Task the old window arranged, a Pane before its Thread and three columns after, keeps the lower tile's tab as the focus leaves it, and each side takes the whole card (#3879)", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window)
  // As the window itself: at a door, the tab's own arrangement.
  const listed = async () =>
    (await window.asWindow("workspaces.list")) as Arranged
  const columns = async () =>
    (await listed()).workspaces.flatMap((one) => one.columns)
  const kinds = async () =>
    (await columns()).map(({ panes }) =>
      panes.map(({ kind }) => kind.split(".")[0])
    )

  await page.setViewportSize({ width: 1440, height: 900 })
  for (const name of ["Files", "Terminal", "Browser"])
    await opens(
      card.getByRole("button", { name: "Open beside the Agent" }),
      name
    )
  await expect
    .poll(async () => (await columns()).flatMap(({ panes }) => panes))
    .toHaveLength(4)
  // As the old window's gestures leave it: each Pane a column of its own,
  // the files before the Thread.
  // A Pane keeps its id as it moves.
  const panes = (await columns()).flatMap(({ panes }) => panes)
  const of = (kind: string) =>
    panes.find((pane) => pane.kind.startsWith(kind))!.id
  const put = (kind: string, beside: string, side: string) =>
    window.asWindow("workspaces.move_pane", {
      pane: of(kind),
      place: { to: "beside", pane: of(beside), side },
    })
  await put("browser", "files", "right")
  await put("terminal", "files", "right")
  const { workspaces } = await listed()
  const home = workspaces.find((one) =>
    one.columns.some(({ panes }) => panes[0].kind.startsWith("agents."))
  )!
  const thread = home.columns.find(({ panes }) =>
    panes[0].kind.startsWith("agents.")
  )!
  await window.asWindow("workspaces.move_column", {
    column: thread.id,
    workspace: home.id,
    index: 1,
  })
  const mixed = [["files"], ["agents"], ["terminal"], ["browser"]]
  await expect.poll(kinds).toEqual(mixed)

  const upper = card.locator("[data-tabs='0'] [data-carries]").getByRole("tab")
  const lower = card.locator("[data-tabs='1'] [data-carries]").getByRole("tab")
  await expect(upper).toHaveCount(1)
  await expect(lower).toHaveCount(2)
  await lower.nth(1).click()
  await expect(lower.nth(1)).toHaveAttribute("aria-selected", "true")
  await upper.click()
  await expect(card.locator("[data-tabs='0']")).toHaveAttribute(
    "data-focused",
    "true"
  )
  await expect(lower.nth(1)).toHaveAttribute("aria-selected", "true")
  // To look at it moved nothing.
  await expect.poll(kinds).toEqual(mixed)

  const press = (name: string) =>
    card.getByRole("button", { name, exact: true }).click()
  await press("The side panel over the card")
  await expect(upper).toHaveCount(1)
  await expect(lower).toHaveCount(2)
  await expect(composer).toBeHidden()
  await expect
    .poll(kinds)
    .toEqual([["agents"], ["files"], ["terminal"], ["browser"]])
  await press("Back beside the Agent")
  await expect(composer).toBeVisible()
  await press("Hide the side panel")
  await expect(upper).toBeHidden()
  await press("Show the side panel")
  await expect(upper).toBeVisible()
})

test("in the card a key, or the Banda menu's line, opens its Pane as a tab beside the Task's Agent, as the + does, and the Task stays in sight (#3956)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const upper = card.locator("[data-tabs='0']")
  const names = () => upper.locator("[data-carries]").allInnerTexts()
  const said = card.getByText("You said: hello")
  await expect(said).toBeVisible()
  await said.click()
  // Files by its key: this Task's, beside its Agent.
  await page.keyboard.press("Alt+KeyE")
  await expect.poll(names).toEqual(["Work"])
  await expect(said).toBeVisible()
  // Again, it is the one there, and no second.
  await said.click()
  await page.keyboard.press("Alt+KeyE")
  await expect.poll(names).toEqual(["Work"])
  // A terminal, asked as the menu's line asks it, with the focus in the
  // Files tab: one more tab beside the Agent, and no tile below.
  await upper.getByRole("tab", { name: "Work", exact: true }).click()
  window.banda("act", "terminal.new")
  await expect.poll(names).toHaveLength(2)
  await expect(card.locator("[data-tabs='1']")).toHaveCount(0)
  await expect(said).toBeVisible()
  // A file the menu's search finds: a tab beside the Agent too (#4635).
  writeFileSync(join(window.dir, "root", "Work", "found.ts"), "export {}\n")
  await said.click()
  const menu = await bandaMenu(page)
  await menu.getByRole("combobox", { name: "Search" }).fill("found.ts")
  const files = menu.getByRole("group", { name: "Results" })
  await expect(files.getByRole("option").first()).toContainText("found.ts")
  await files.getByRole("option").first().click()
  await expect.poll(names).toHaveLength(3)
  await expect(upper.getByRole("tab", { name: "found.ts" })).toBeVisible()
  await expect(said).toBeVisible()
  await shoot("key")
})

test("Alt+W leaves a Task's Agent, which has no ×, and closes a Pane beside it, which Ctrl+Shift+T brings back (row 56; #4248)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const upper = card.locator("[data-tabs='0']")
  const names = () => upper.locator("[data-carries]").allInnerTexts()
  const said = card.getByText("You said: hello")
  await said.click()
  await page.keyboard.press("Alt+KeyE")
  await expect.poll(names).toEqual(["Work"])
  // The Agent in focus: the key leaves it, and its Pane.
  await said.click()
  await page.keyboard.press("Alt+KeyW")
  await page.waitForTimeout(300)
  await expect(said).toBeVisible()
  await expect.poll(names).toEqual(["Work"])
  // Files in focus: it closes, and comes back.
  await upper.getByRole("tab", { name: "Work", exact: true }).click()
  await page.keyboard.press("Alt+KeyW")
  await expect.poll(names).toEqual([])
  await expect(said).toBeVisible()
  await page.keyboard.press("Control+Shift+KeyT")
  await expect.poll(names).toEqual(["Work"])
})

test("archived, a Task closes its Panes with it: Files at once, and a terminal that runs a program asks first, under its tab (#4249)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const upper = card.locator("[data-tabs='0']")
  const names = () => upper.locator("[data-carries]").allInnerTexts()
  const said = card.getByText("You said: hello")
  await said.click()
  await page.keyboard.press("Alt+KeyE")
  await expect.poll(names).toEqual(["Work"])
  await upper.getByRole("tab", { name: "Work", exact: true }).click()
  window.banda("act", "terminal.new")
  await expect.poll(names).toHaveLength(2)
  // The terminal runs a program, which its label says.
  const screen = card.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("sleep 300")
  await page.keyboard.press("Enter")
  await expect(upper.getByRole("tab", { name: /sleep/ })).toBeVisible()

  // Archived from its card's menu in the list.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await sidebar
    .getByRole("option", { name: /^hello,/ })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Archive/ }).click()
  const ask = page.getByRole("dialog", { name: "Close this Pane?" })
  await expect(ask).toContainText("sleep")
  await expect(ask).toContainText("still runs. Closing ends it.")
  await expect(said).toBeHidden()
  await expect(
    card.getByRole("tab", { name: "Work", exact: true })
  ).toHaveCount(0)
  // Under the Pane's name, clear of the toast "Archived" at the right.
  const toast = page.getByRole("listitem").filter({ hasText: "Archived" })
  const [asks, says] = [
    (await ask.boundingBox())!,
    (await toast.boundingBox())!,
  ]
  expect(asks.x + asks.width).toBeLessThan(says.x)
  await shoot("archive-asks")
  await ask.getByRole("button", { name: /^Close/ }).click()
  await expect(ask).toBeHidden()
  await expect(page.getByRole("tab", { name: /sleep/ })).toHaveCount(0)
})

test("archived with terminals that run programs, a Task asks about each in turn: the next question has the keys, but after a press elsewhere, and a held Enter answers one (#4763)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const screen = card.getByRole("region", { name: "Terminal screen" })
  for (const program of ["sleep 301", "sleep 302", "sleep 303"]) {
    window.banda("act", "terminal.new")
    await expect(card.getByRole("tab", { selected: true })).not.toHaveText(
      /sleep/
    )
    await expect(screen).toHaveAttribute("data-state", "running")
    await screen.click()
    await page.keyboard.type(program)
    await page.keyboard.press("Enter")
    await expect(
      card.getByRole("tab", { name: new RegExp(program) })
    ).toBeVisible()
  }
  await page
    .getByRole("complementary", { name: "Sidebar" })
    .getByRole("option", { name: /^hello,/ })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Archive/ }).click()

  const ask = page.getByRole("dialog", { name: "Close this Pane?" })
  const close = ask.getByRole("button", { name: /^Close/ })
  /** The program the question shown is about, once it is not `last`. */
  const about = async (last = "none") => {
    await expect(ask).toContainText(/sleep 30\d/)
    await expect(ask).not.toContainText(last)
    return /sleep 30\d/.exec((await ask.textContent())!)![0]
  }
  const first = await about()
  await expect(close).toBeFocused()
  // A press elsewhere keeps it, and the next leaves the keys there.
  await screen.click()
  const second = await about(first)
  await page.waitForTimeout(300)
  await expect(close).not.toBeFocused()
  // Held down, Enter closes the one asked about, and not the next, which
  // has the keys.
  await close.focus()
  await page.keyboard.down("Enter")
  const third = await about(second)
  await expect(close).toBeFocused()
  for (let n = 0; n < 5; n++) await page.keyboard.down("Enter")
  await page.waitForTimeout(300)
  await expect(ask).toContainText(third)
  await page.keyboard.up("Enter")
  await expect(close).toBeFocused()
  // The last one kept, the keys are its Pane's.
  await page.keyboard.press("Escape")
  await expect(ask).toBeHidden()
  await expect(
    page.getByRole("textbox", { name: "Terminal input" })
  ).toBeFocused()
})

test("Alt+Minus goes to the Task shown before and again forth, from the Agent and a terminal alike, and the head stays quiet but after a link (#4264)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await send(window, "Write the docs")
  await page.setViewportSize({ width: 1440, height: 900 })
  const head = card.locator("header[data-form='lead']")
  const back = head.locator("button[title^='Back to']")
  const title = head.locator("h2")
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const pick = async (name: RegExp) => {
    await sidebar.getByRole("option", { name }).click()
  }

  // Drawn before the pointer comes: the list takes no new line under it.
  await expect(lineOf(page, "Write the docs")).toBeVisible()
  await pick(/^hello,/)
  await expect(title).toHaveText("hello")
  await pick(/^Write the docs,/)
  await expect(title).toHaveText("Write the docs")
  await expect(back).toHaveCount(0)

  // The key goes back, and again forth.
  await card.getByText("You said: Write the docs").click()
  await page.keyboard.press("Alt+Minus")
  await expect(title).toHaveText("hello")
  await page.keyboard.press("Alt+Minus")
  await expect(title).toHaveText("Write the docs")
  await page.keyboard.press("Alt+Minus")
  await expect(title).toHaveText("hello")
  await expect(back).toHaveCount(0)

  // From a terminal in focus too: the window takes the key first.
  const upper = card.locator("[data-tabs='0']")
  await card.getByText("You said: hello").click()
  await page.keyboard.press("Alt+KeyE")
  await upper.getByRole("tab", { name: "Work", exact: true }).click()
  window.banda("act", "terminal.new")
  const screen = card.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.press("Alt+Minus")
  await expect(title).toHaveText("Write the docs")
})

test("a Task a chat names opens as its own card, with the way back in its head until it is left; one the Agent asked opens as a tab of its card; Alt+Minus goes back after any move (#4264)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "Lead by hand")
  const starter = { dir: await passOf(window) }
  const asked = await agentCalls(starter, "send", {
    harness: "fake",
    text: "Read the docs",
  })
  expect(asked.isError).toBeFalsy()
  await expect
    .poll(() => threadNamed(window, "Read the docs")?.latest?.state)
    .toBe("done")
  await page.setViewportSize({ width: 1440, height: 900 })
  const card = page.locator("[data-next-card]")
  const head = card.locator("header[data-form='lead']")
  const title = head.locator("h2")
  const back = head.locator("button[title^='Back to']")
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const pick = (name: RegExp) => sidebar.getByRole("option", { name }).click()

  // Picked in the list, a Task's head is quiet; the key goes back still.
  await pick(/^Read the docs,/)
  await expect(title).toHaveText("Read the docs")
  await pick(/^Lead by hand,/)
  await expect(title).toHaveText("Lead by hand")
  await expect(back).toHaveCount(0)
  await card.getByText("You said: Lead by hand").click()
  await page.keyboard.press("Alt+Minus")
  await expect(title).toHaveText("Read the docs")
  await expect(back).toHaveCount(0)

  // The Task that asked, named in this chat: its own card, the way back
  // in its head.
  await card
    .getByRole("button", { name: /by Lead by hand$/ })
    .first()
    .click()
  await expect(title).toHaveText("Lead by hand")
  await expect(back).toHaveText("Read the docs")
  await expect(back).toHaveAttribute("title", "Back to Read the docs (Alt+-)")
  // The toast of the Tasks done would cover the head's corner.
  await page.addStyleTag({
    content: "[data-sonner-toast] { display: none !important }",
  })
  await shoot("follow")
  await page.setViewportSize({ width: 728, height: 900 })
  await expect(back).toBeVisible()
  await shoot("follow-728")
  await page.setViewportSize({ width: 1440, height: 900 })
  // Back by it, and the head is quiet again, there and here.
  await back.click()
  await expect(title).toHaveText("Read the docs")
  await expect(back).toHaveCount(0)
  await page.keyboard.press("Alt+Minus")
  await expect(title).toHaveText("Lead by hand")
  await expect(back).toHaveCount(0)

  // Give the card a panel before opening the other Task in it (#4919).
  await card.getByText("You said: Lead by hand").click()
  await page.keyboard.press("Alt+KeyE")
  await expect(card.getByRole("tab", { name: "Work" })).toBeVisible()
  // What its Agent asked is of its work: a tab of its card.
  await card.getByRole("button", { name: /Answered by Read the docs$/ }).click()
  await expect(title).toHaveText("Lead by hand")
  const tab = card.getByRole("tab", { name: /^Read the docs/ })
  await expect(tab).toHaveAttribute("aria-selected", "true")

  // Give the visible panel the card, keep it across a reload and give it
  // back by the button, the other Task still in focus.
  await page.keyboard.press("Alt+KeyF")
  const restore = card.getByRole("button", { name: "Back beside the Agent" })
  await expect(restore).toBeVisible()
  await expect(title).toBeHidden()
  await page.reload()
  await expect(restore).toBeVisible()
  await expect(tab).toHaveAttribute("aria-selected", "true")
  await restore.click()
  await expect(title).toBeVisible()
  await expect(tab).toHaveAttribute("aria-selected", "true")
  await expect(card.locator("[data-tabs='0']")).toHaveAttribute(
    "data-focused",
    "true"
  )
})

test("Alt+S and the Banda menu both offer Undo, including when Files has focus (#5159)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  const hello = card.getByText("You said: hello")
  await page.setViewportSize({ width: 1440, height: 900 })
  const undo = page
    .getByRole("listitem")
    .filter({ hasText: "Archived" })
    .getByRole("button", { name: "Undo" })
  await hello.click()
  await page.keyboard.press("Alt+KeyS")
  await expect(hello).toBeHidden()
  await undo.click()
  await expect(hello).toBeVisible()
  await expect(undo).toHaveCount(0)

  // The group belongs to the Task, although focus is in Files.
  await hello.click()
  await page.keyboard.press("Alt+KeyE")
  const upper = card.locator("[data-tabs='0']")
  const files = upper.getByRole("tab", { name: "Work", exact: true })
  await files.click()
  await expect(upper).toHaveAttribute("data-focused", "true")
  const menu = await bandaMenu(page)
  await menu.getByRole("combobox", { name: "Search" }).fill("hello")
  await expect(menu.getByRole("option").first()).toContainText("hello")
  await page.keyboard.press("Tab")
  await menu.getByText("Archive thread", { exact: true }).click()
  await expect(files).toBeHidden()
  await expect(hello).toBeHidden()
  await undo.click()
  await expect(hello).toBeVisible()
  await expect(files).toBeVisible()
})

test("the Undo of an archive opens the card it closed again where it was in front, with its Files, and no card of one that was not (#4281, #4312)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await send(window, "Write the docs")
  await page.setViewportSize({ width: 1440, height: 900 })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const row = (name: RegExp) => sidebar.getByRole("option", { name })
  const archive = async (name: RegExp) => {
    await row(name).click({ button: "right" })
    await page.getByRole("menuitem", { name: /^Archive/ }).click()
    const toast = page.getByRole("listitem").filter({ hasText: "Archived" })
    await toast.getByRole("button", { name: "Undo" }).click()
  }

  // The card in front, with its Files: archived, its card goes, Files
  // with it; its Undo brings both back.
  await row(/^hello,/).click()
  const hello = card.getByText("You said: hello")
  await expect(hello).toBeVisible()
  const upper = card.locator("[data-tabs='0']")
  const names = () => upper.locator("[data-carries]").allInnerTexts()
  await hello.click()
  await page.keyboard.press("Alt+KeyE")
  await expect.poll(names).toEqual(["Work"])
  await shoot("undo-before-archive")
  await row(/^hello,/).click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Archive/ }).click()
  await expect(hello).toBeHidden()
  await expect.poll(names).toEqual([])
  await page
    .getByRole("listitem")
    .filter({ hasText: "Archived" })
    .getByRole("button", { name: "Undo" })
    .click()
  await expect(hello).toBeVisible()
  await expect(row(/^hello,/)).toBeVisible()
  await expect.poll(names).toEqual(["Work"])
  await shoot("undo-brings-group")

  // One not in front: its Undo brings it back to the list, and the card
  // stays as it is.
  await archive(/^Write the docs,/)
  await expect(row(/^Write the docs,/)).toBeVisible()
  await expect(hello).toBeVisible()
  await expect(card.getByText("You said: Write the docs")).toHaveCount(0)
})
