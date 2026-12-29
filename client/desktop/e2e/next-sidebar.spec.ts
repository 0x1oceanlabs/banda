/**
 * The new window's sidebar (ADR 0188, #2742): its list in sections, as the
 * Person uses it. Its pictures are `next-sidebar-*.png`, in the dark and
 * the light.
 */
import { expect, type Locator, type Page, test } from "@playwright/test"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  addWork,
  call,
  cardTask,
  GLASS,
  leaveSidebar,
  placeOf,
  projectId,
  send,
  sidebarOf,
  sized,
  startWindow,
  textOf,
  threadNamed,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** The card of the Task named `title` in `scope`. */
const cardOf = (scope: Page | Locator, title: string) =>
  scope.getByRole("option", { name: new RegExp(`^${title},`) })

/** The sidebar's picture, `next-sidebar-<name>-<mode>.png`. */
async function shoot(name: string) {
  const { page, dir } = window
  wallpaper(dir)
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(
      join(dir, "config/look.toml"),
      `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
    )
    const dark = expect(page.locator("html"))
    await (mode === "dark" ? dark : dark.not).toHaveClass(/\bdark\b/)
    // The desk's picture paints a frame after the look comes.
    await page.waitForTimeout(250)
    await page.screenshot({
      path: `test-results/next-sidebar-${name}-${mode}.png`,
    })
  }
}

test("a Task pinned from its menu, or by P on its card, stands in Pinned, above Your turn and in no other section, even while it calls, until it is unpinned (#3773, #3927)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  for (const text of ["read one", "read two", "wait one", "sleep one"])
    await send(window, text)
  const thread = (title: string) => threadNamed(window, title)!.id
  call(window, "agents.read", { thread: thread("read two") })
  call(window, "agents.later", { thread: thread("sleep one"), after: "2h" })
  const sidebar = sidebarOf(page)
  const pinned = placeOf(sidebar, "Pinned")
  const turn = placeOf(sidebar, "Your turn")
  await expect(cardOf(turn, "read one")).toBeVisible()
  await expect(pinned).toHaveCount(0)

  const choose = async (title: string, row: "Pin" | "Unpin") => {
    await cardOf(sidebar, title).click({ button: "right" })
    // The row says its key after its name.
    await page.getByRole("menuitem", { name: new RegExp(`^${row}\\b`) }).click()
    // The list holds still under the pointer: it leaves.
    await leaveSidebar(page)
  }
  await choose("wait one", "Pin")
  await expect(cardOf(pinned, "wait one")).toBeVisible()
  await choose("read one", "Pin")
  await expect(cardOf(pinned, "read one")).toBeVisible()
  // Each once, the first pinned first, and no number at the head.
  await expect(cardOf(sidebar, "read one")).toHaveCount(1)
  await expect(pinned.first()).toHaveText("Pinned")
  await expect
    .poll(async () => {
      const [first, second, head] = await Promise.all(
        [
          cardOf(sidebar, "wait one"),
          cardOf(sidebar, "read one"),
          placeOf(sidebar, "Open").first(),
        ].map((at) => at.boundingBox())
      )
      return first!.y < second!.y && second!.y < head!.y
    })
    .toBe(true)
  await shoot("pinned")

  await choose("read one", "Unpin")
  await expect(cardOf(turn, "read one")).toBeVisible()
  await expect(cardOf(pinned, "read one")).toHaveCount(0)
  await expect(cardOf(pinned, "wait one")).toBeVisible()

  // P pins the card picked, and takes the pin off again; the pick stays.
  await cardOf(sidebar, "read one").click({ button: "right" })
  await expect(page.getByRole("menuitem", { name: /^Pin\b/ })).toContainText(
    "P"
  )
  await page.screenshot({ path: "test-results/next-sidebar-pin-key.png" })
  await page.keyboard.press("Escape")
  await leaveSidebar(page)
  await sidebar.getByRole("listbox").focus()
  await page.keyboard.press("Home")
  const picked = cardOf(sidebar, "read one")
  await expect(async () => {
    if ((await picked.getAttribute("aria-selected")) !== "true")
      await page.keyboard.press("ArrowDown")
    await expect(picked).toHaveAttribute("aria-selected", "true", {
      timeout: 200,
    })
  }).toPass()
  await page.keyboard.press("p")
  await expect(cardOf(pinned, "read one")).toBeVisible()
  await expect(cardOf(pinned, "read one")).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await page.keyboard.press("p")
  await expect(cardOf(turn, "read one")).toBeVisible()
  await expect(cardOf(pinned, "read one")).toHaveCount(0)
})

test("after Unarchive by Alt+S, a new Undo cannot restore the first archive’s pin (#5159)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  const hello = card.getByText("You said: hello")
  await expect(hello).toBeVisible()
  const sidebar = sidebarOf(page)
  const pinned = cardOf(placeOf(sidebar, "Pinned"), "hello")
  const archive = placeOf(sidebar, "Archive")
  const undo = page.getByRole("button", { name: "Undo", exact: true })
  call(window, "agents.pin", {
    thread: threadNamed(window, "hello")!.id,
    pinned: true,
  })
  await pinned.click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Archive/ }).click()
  await expect(hello).toBeHidden()
  await expect(undo).toBeVisible()

  // Bring the Task back by hand while the first Undo still shows.
  await leaveSidebar(page)
  await archive.first().click()
  await cardOf(archive, "hello").click()
  await hello.click()
  await page.keyboard.press("Alt+KeyS")
  await expect(archive).toHaveCount(0)
  await expect(pinned).toHaveCount(0)
  await expect(undo).toHaveCount(0)

  // Undo belongs to the second archive, when this Task had no pin.
  await page.keyboard.press("Alt+KeyS")
  await expect(hello).toBeHidden()
  await undo.click()
  await expect(hello).toBeVisible()
  await expect(cardOf(placeOf(sidebar, "Open"), "hello")).toBeVisible()
  await expect(pinned).toHaveCount(0)
})

test("the open Task and its Panes are one block: a click on its card goes to its Agent, the next folds its Panes, the next shows them; another Task opened takes the block (#3782)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  // None at work beside the terminal: the window would not close (#3796).
  await send(window, "read one")
  const { card: shown, composer } = await cardTask(window, "Some code")
  // The reply starts with “You said: ”, so a fence cannot.
  await composer.fill("Some code:\n\n```bash\necho hi\n```")
  await composer.press("Enter")
  // Run opens a terminal in the Task's Group, with the focus.
  await shown
    .locator("[data-quotable] [data-streamdown=code-block]")
    .getByRole("button", { name: "Run", exact: true })
    .click()
  const focused = page.locator('section[data-tile][data-focused="true"]')
  await expect(
    focused.getByRole("region", { name: "Terminal screen" })
  ).toBeVisible()
  const terminal = (await focused.getAttribute("data-tile"))!

  const sidebar = sidebarOf(page)
  const card = cardOf(sidebar, "Some code")
  const row = sidebar.locator(`[data-pane="${terminal}"]`)
  /** The items of the block, top down, by the fill they share. */
  const block = sidebar.locator("[data-open-task]")
  await expect(row).toBeVisible()
  await expect(block).toHaveCount(2)
  await expect(card).toHaveAttribute("aria-expanded", "true")
  const boxes = await block.evaluateAll((all) =>
    all.map((one) => one.getBoundingClientRect())
  )
  // One under the other, with nothing between.
  expect(boxes[0]!.bottom).toBeCloseTo(boxes[1]!.top, 0)
  await leaveSidebar(page)
  await shoot("block")

  // From the terminal, the card goes to the Task's Agent; then it folds.
  await card.click()
  await expect(focused).not.toHaveAttribute("data-tile", terminal)
  await expect(row).toBeVisible()
  await card.click()
  await expect(row).toHaveCount(0)
  await expect(block).toHaveCount(1)
  await card.click()
  await expect(row).toBeVisible()
  // ← and → do the same on the card picked.
  await sidebar.getByRole("listbox").focus()
  await page.keyboard.press("ArrowLeft")
  await expect(row).toHaveCount(0)
  await page.keyboard.press("ArrowRight")
  await expect(row).toBeVisible()

  // Another Task takes the block, and this one's Panes go with it.
  await cardOf(sidebar, "read one").click()
  await expect(block).toHaveCount(1)
  await expect(block).toContainText("read one")
  await expect(row).toHaveCount(0)
})

test("a row chosen moves no other: each stands where it stood, whichever is open (#5716)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  for (const words of ["read one", "read two", "read three", "read four"])
    await send(window, words)
  const sidebar = sidebarOf(page)
  const names = ["read four", "read three", "read two", "read one"]
  // What is read takes a Task out of Your turn: each is opened once first.
  for (const name of names) await cardOf(sidebar, name).click()
  await expect(sidebar.locator("[data-open-task]")).toContainText("read one")
  const tops = () =>
    Promise.all(
      names.map(async (name) => (await cardOf(sidebar, name).boundingBox())!.y)
    )
  const seen = []
  for (const name of names) {
    await cardOf(sidebar, name).click()
    await expect(sidebar.locator("[data-open-task]")).toContainText(name)
    seen.push(await tops())
  }
  for (const one of seen) expect(one).toEqual(seen[0])
})

test("the Arcs' folder is one card over New, which stays as the list scrolls; its chevron shows the Arcs under the main one (#3793)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const arcs = ["Arc of Work", "Arc of Site", "Arc of Infra"]
  for (const text of [...arcs, "read one", "wait one"]) await send(window, text)
  for (const title of arcs)
    call(window, "agents.make_arc", {
      task: threadNamed(window, title)!.id,
      arc: true,
    })
  const sidebar = sidebarOf(page)
  const card = sidebar.locator("[data-arcs]")
  const lines = card.locator("[data-arc]")
  await expect(lines).toHaveCount(1)
  await leaveSidebar(page)
  await shoot("arcs-folded")
  await card.getByRole("button", { name: "The Arcs under it" }).click()
  await expect(lines).toHaveCount(3)
  const bottom = async (at: Locator) => {
    const box = (await at.boundingBox())!
    return box.y + box.height
  }
  const add = sidebar.getByRole("button", { name: /^New/ })
  expect(await bottom(card)).toBeLessThanOrEqual((await add.boundingBox())!.y)
  await leaveSidebar(page)
  await shoot("arcs")

  // In a low window the list scrolls under New, and the card stays.
  await page.setViewportSize({ width: 1280, height: 300 })
  const top = (await card.boundingBox())!.y
  await cardOf(sidebar, "wait one").scrollIntoViewIfNeeded()
  await expect(cardOf(sidebar, "wait one")).toBeInViewport()
  expect((await card.boundingBox())!.y).toBe(top)
})

test("hidden by the logo, the sidebar slides out over the card from the window's edge and from the logo, its menu keeps it out, and it goes as the pointer leaves; the logo's click shows it for good (#3795)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "read one")
  const sidebar = sidebarOf(page)
  const logo = page.locator("[data-logo]")
  const slid = page.locator("[data-slid]")
  const main = page.locator("main")
  await expect(sidebar).toBeVisible()
  await logo.click()
  await expect(sidebar).toHaveCount(0)
  const card = (await main.boundingBox())!
  await page.mouse.move(card.width / 2, card.y + card.height / 2)

  // From the edge, over the card, which keeps its place.
  await expect(async () => {
    await page.mouse.move(card.width / 2, card.y + card.height / 2)
    await page.mouse.move(2, card.y + card.height / 2)
    await expect(slid).toHaveAttribute("data-slid", "out", { timeout: 200 })
  }).toPass()
  await expect(cardOf(sidebar, "read one")).toBeVisible()
  expect(await main.boundingBox()).toEqual(card)
  await cardOf(sidebar, "read one").hover()
  await shoot("slid")

  // A menu of the list's keeps it out, and does what it says.
  await cardOf(sidebar, "read one").click({ button: "right" })
  const pin = page.getByRole("menuitem", { name: /^Pin\b/ })
  await pin.hover()
  await page.mouse.move(card.width / 2, card.y + card.height - 20)
  await page.waitForTimeout(600)
  await expect(slid).toHaveAttribute("data-slid", "out")
  await pin.click()
  await leaveSidebar(page)
  await expect(slid).toHaveCount(0)

  // From the logo after a rest on it; its click shows it for good.
  await logo.hover()
  await expect(cardOf(placeOf(sidebar, "Pinned"), "read one")).toBeVisible()
  await logo.click()
  await leaveSidebar(page)
  await expect(slid).toHaveCount(0)
  await expect(sidebar).toBeVisible()
  expect((await main.boundingBox())!.x).toBeGreaterThan(card.x)
})

test("Quiet is the Bar's bell's, with the last notices under it: its switch turns Quiet on, the bell and the Mark say so, and the sidebar's foot has no bell (#4436)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const sidebar = sidebarOf(page)
  const banner = page.getByRole("banner")
  const logo = banner.getByRole("button", { name: /^Banda(:|$)/ })
  const bell = banner.getByRole("button", { name: /^(Notifications|Quiet)/ })
  await expect(
    sidebar.getByRole("button", { name: /^(Notifications|Quiet)/ })
  ).toHaveCount(0)
  await expect(bell).toHaveAccessibleName("Notifications")
  await expect(bell).toHaveAttribute(
    "data-tip",
    "Notifications · Quiet (Alt+Q)"
  )
  await expect(logo.locator("[data-quiet]")).toHaveCount(0)
  await bell.click()
  const card = page.getByRole("dialog", { name: "Notifications" })
  const quiet = card.getByRole("region", { name: "Quiet" })
  await expect(quiet).toContainText(
    "No sounds, no notifications, marks do not call. The inbox still fills."
  )
  await expect(quiet.getByRole("button")).toHaveText([
    "30 minutes",
    "1 hour",
    /^Until (tomorrow )?9:00$/,
  ])
  await expect(
    card.getByRole("region", { name: "The last notifications" })
  ).toBeVisible()
  await shoot("bell-card")
  const turn = quiet.getByRole("switch", { name: "Quiet" })
  await turn.click()
  await expect(turn).toHaveAttribute("aria-checked", "true")
  await expect(bell).toHaveAccessibleName("Quiet on")
  await expect(bell).toHaveAttribute("data-quiet", "")
  await expect(logo).toHaveAccessibleName(/Quiet on/)
  await expect(logo.locator("[data-quiet]")).toHaveCount(1)
  await shoot("bell-quiet-on")
  await page.keyboard.press("Escape")
  await expect(card).toBeHidden()
  await bell.click()
  await turn.click()
  await expect(bell).toHaveAccessibleName("Notifications")
})

test("the view button in the new sidebar's foot, before the gear, switches layout and lines, each written in sidebar.toml (#4241)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await cardTask(window)
  for (const text of ["read one", "wait one"]) await send(window, text)
  await page.setViewportSize({ width: 1440, height: 900 })
  const sidebar = sidebarOf(page)
  const view = sidebar.getByRole("button", { name: "View" })
  const gear = sidebar.getByRole("button", { name: "Settings" })
  expect((await view.boundingBox())!.x).toBeLessThan(
    (await gear.boundingBox())!.x
  )
  // A card's lines, as many as it draws.
  const lines = (title: string) =>
    cardOf(sidebar, title).evaluate((card) => card.childElementCount)
  const linesAre = async (turn: number, other: number) => {
    await expect.poll(() => lines("read one")).toBe(turn)
    await expect.poll(() => lines("wait one")).toBe(other)
  }
  // Two lines throughout.
  await expect(cardOf(placeOf(sidebar, "Your turn"), "read one")).toBeVisible()
  await linesAre(2, 2)

  const menu = page.getByRole("dialog", { name: "View" })
  await view.click()
  await expect(menu.getByRole("radio")).toHaveText([
    "Inbox",
    "Projects",
    "1",
    "2",
    "Oldest",
    "Newest",
  ])
  await expect(menu.getByRole("radio", { checked: true })).toHaveText([
    "Inbox",
    "2",
    "Oldest",
  ])
  await expect(
    menu.getByRole("switch", { name: "Show Arc's Tasks in the sidebar" })
  ).toBeChecked()
  // The old window's own rows are not here, nor the file.
  await expect(menu.getByText("Group by")).toHaveCount(0)
  await expect(menu.getByText("Edit sidebar.toml")).toHaveCount(0)
  await shoot("view-menu")

  const pick = async (
    choice: "1" | "2" | "Projects" | "Inbox",
    line: RegExp
  ) => {
    await menu.getByRole("radio", { name: choice, exact: true }).click()
    await expect
      .poll(() => textOf(join(dir, "config/sidebar.toml")))
      .toMatch(line)
  }
  await pick("1", /^card = 1$/m)
  await linesAre(1, 1)
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  await leaveSidebar(page)
  await shoot("lines-1")
  await view.click()
  await pick("2", /^card = 2$/m)
  await linesAre(2, 2)
  await page.keyboard.press("Escape")
  await leaveSidebar(page)
  await shoot("lines-2")
  await view.click()
  await pick("Projects", /^group = "project"$/m)
  const project = sidebar.locator("[data-head] [data-group]").first()
  await expect(project).toBeVisible()
  await expect(cardOf(sidebar, "read one")).toBeVisible()
  await pick("Inbox", /^group = "none"$/m)
  await expect(project).toBeHidden()
  await linesAre(2, 2)
  // At the width of a reply the card stands over the list, and the menu
  // is opened from the list again.
  await page.setViewportSize({ width: 728, height: 900 })
  await page.getByRole("button", { name: /^Back to the list/ }).click()
  await view.click()
  await expect(menu.getByRole("radio", { checked: true })).toHaveText([
    "Inbox",
    "2",
    "Oldest",
  ])
  await shoot("view-menu-728")
})

test("with the sidebar hidden, the counts' small inbox's \"1 at work ›\" shows the list with the pick on Working's card, its ring on (#4252)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  for (const text of ["read one", "wait one"]) await send(window, text)
  await page.setViewportSize({ width: 1440, height: 900 })
  const sidebar = sidebarOf(page)
  await expect(cardOf(placeOf(sidebar, "Working"), "wait one")).toBeVisible()
  await page.keyboard.press("Alt+KeyA")
  await expect(sidebar).toBeHidden()
  await page
    .getByRole("banner")
    .getByRole("button", { name: /at work/ })
    .click()
  await page
    .getByRole("dialog", { name: "Inbox" })
    .getByRole("button", { name: /at work/ })
    .click()
  const list = sidebar.getByRole("listbox", { name: "Tasks" })
  await expect(list).toBeFocused()
  await expect(list).toHaveAttribute("data-keyed", "")
  await expect(cardOf(sidebar, "wait one")).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await shoot("at-work")
})

test("a Pane's row in the new sidebar opens a menu of what the card draws alone: Zoom, its own window and Close, and no width, column or workspace (#2742, walk 3)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Files" }).click()
  const row = sidebarOf(page).locator("[role=option][data-pane]")
  await expect(row).toHaveCount(1)
  await row.click({ button: "right" })
  const menu = page.getByRole("menu", { name: "Pane menu" })
  await expect(menu.getByRole("menuitem")).toHaveText([
    /^Zoom/,
    // A browser's tab at a door, the desktop's window (#4610).
    test.info().project.metadata.door === true
      ? /^In its own tab/
      : /^In its own window/,
    /^Close/,
  ])
  await expect(menu.getByText("Width")).toHaveCount(0)
  await shoot("pane-menu")
  await page.keyboard.press("Escape")
  await expect(menu).toHaveCount(0)
  // Its Zoom gives the Pane the whole window, as Alt+Shift+F does.
  await row.click({ button: "right" })
  await menu.getByRole("menuitem", { name: /^Zoom/ }).click()
  const back = page.getByRole("button", { name: /^Back in the card/ })
  await expect(back).toBeVisible()
  await back.click()
  await expect(back).toHaveCount(0)
  // Its Close closes the Pane.
  await row.click({ button: "right" })
  await menu.getByRole("menuitem", { name: /^Close/ }).click()
  await expect(row).toHaveCount(0)
})

test("the list of every action and its key names what the new window has: no digit of the old sidebar's tabs, no view of its groups, no column (#3957)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "read one")
  await expect(page.locator("[data-next-card]")).toBeVisible()
  await page.keyboard.press("Alt+KeyK")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const row = (name: string | RegExp) => menu.getByRole("option", { name })
  await expect(row(/^Archive the card picked/)).toBeAttached()
  for (const gone of [/^Show the Inbox/, /^Show Working/, /^Sidebar view/])
    await expect(row(gone)).toHaveCount(0)
  await expect(row(/the column|workspace/i)).toHaveCount(0)
  for (const head of ["Columns", "Workspaces"])
    await expect(menu.getByRole("group", { name: head })).toHaveCount(0)
  await row(/^The Agent or the side panel over the whole card/).hover()
  await shoot("keys")
})

test("Alt+L gives the list the focus on the open Task's card, from the chat or with the sidebar hidden; the arrows walk it, Enter opens a card with the focus in its chat, Esc goes back to the chat; a click still goes to the chat (#4225)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  // Working follows both Your turn and Open. Reading the first answer
  // cannot move it below the next card while the list has the keys (#5047).
  for (const text of ["read one", "wait two"]) await send(window, text)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  const chat = page
    .getByRole("textbox", { name: "Message to Fake AI" })
    .locator("visible=true")
  // A click goes to the chat, as before.
  await cardOf(sidebar, "read one").click()
  await leaveSidebar(page)
  await expect(chat).toBeFocused()

  await page.keyboard.press("Alt+KeyL")
  await expect(list).toBeFocused()
  await expect(cardOf(sidebar, "read one")).toHaveAttribute(
    "aria-selected",
    "true"
  )
  // The pick's ring shows, as a key brought it.
  await expect(list).toHaveAttribute("data-keyed", "")
  await page.setViewportSize({ width: 1440, height: 900 })
  await shoot("list-key")

  // The arrows walk it, and Enter opens the card picked, its chat in focus.
  const two = cardOf(sidebar, "wait two")
  await page.keyboard.press("ArrowDown")
  await expect(list.getByRole("option", { name: /^Working/ })).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await page.keyboard.press("ArrowDown")
  await expect(two).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Enter")
  await expect(two).toHaveAttribute("aria-current", "true")
  await expect(chat).toBeFocused()

  // Esc gives the focus back to the chat's Pane: what is typed goes to
  // its composer.
  await page.keyboard.press("Alt+KeyL")
  await expect(list).toBeFocused()
  await expect(two).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Escape")
  await expect(list).not.toBeFocused()
  await page.keyboard.type("back")
  await expect(chat).toContainText("back")

  // Hidden, the sidebar shows with the focus in its list.
  await page.locator("[data-logo]").click()
  await expect(sidebar).toHaveCount(0)
  await page.keyboard.press("Alt+KeyL")
  await expect(list).toBeFocused()
  await expect(two).toHaveAttribute("aria-selected", "true")
})

test("Alt+L reveals the current card after scrolling away and Enter uncovers its chat (#4445, #4446)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "read one")
  for (let i = 0; i < 5; i++) await send(window, `wait ${i}`)
  const sidebar = sidebarOf(page)
  const current = cardOf(sidebar, "read one")
  await current.click()
  await leaveSidebar(page)
  const chat = page.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(chat).toBeFocused()

  await page.setViewportSize({ width: 1440, height: 300 })
  const viewport = sidebar.locator("[data-slot=scroll-area-viewport]")
  await viewport.evaluate((list) => {
    list.scrollTop = list.scrollHeight
  })
  await expect(current).not.toBeInViewport()
  await page.keyboard.press("Alt+KeyL")
  await expect(current).toHaveAttribute("aria-selected", "true")
  await expect(current).toBeInViewport({ ratio: 1 })

  await page.keyboard.press("Escape")
  await page.setViewportSize({ width: 728, height: 900 })
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+KeyL")
  await expect(sidebar.getByRole("listbox")).toBeFocused()
  await expect(current).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Enter")
  await expect(sidebar).toBeHidden()
  await page.keyboard.type("back")
  await expect(chat).toContainText("back")
})

test("in a narrow window the list shown in the card's place has the keys: the arrows pick, and Esc or Alt+A again gives them back to the chat; beside the card, Alt+A leaves them there (#4823)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  // Keep the cards consecutive. An answer read while the list is hidden
  // could put a section heading between them (#5047).
  for (const text of ["wait one", "wait two"]) await send(window, text)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  const one = cardOf(sidebar, "wait one")
  const two = cardOf(sidebar, "wait two")
  await two.click()
  await leaveSidebar(page)
  const chat = page.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(chat).toBeFocused()

  // Beside the card, the focus stays in the chat.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toHaveCount(0)
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await expect(chat).toBeFocused()

  await sized(window, 700, 800)
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await expect(list).toBeFocused()
  await expect(two).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("ArrowUp")
  await expect(one).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Escape")
  await expect(sidebar).toBeHidden()
  await expect(chat).toBeFocused()

  await page.keyboard.press("Alt+A")
  await expect(list).toBeFocused()
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()
  await expect(chat).toBeFocused()

  // By the logo and by the way back at the card's head too.
  await page.locator("[data-logo]").click()
  await expect(list).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(chat).toBeFocused()
  await page.getByRole("button", { name: /^Back to the list/ }).click()
  await expect(list).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(chat).toBeFocused()

  // Shown under Settings, it has them once Settings goes.
  window.banda("act", "settings.open")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  const inSettings = () =>
    settings.evaluate((settings) => settings.contains(document.activeElement))
  await expect.poll(inSettings).toBe(true)
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await page.waitForTimeout(200)
  expect(await inSettings()).toBe(true)
  await page.keyboard.press("Escape")
  await expect(settings).toBeHidden()
  await expect(list).toBeFocused()
})

test("in a narrow window the list across the card has the keys again once what lay over it goes: the overview, a menu of the message box, or the question before a Pane closes (#4838)", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  // A terminal in the Task's card runs a program, which is asked about.
  await page.setViewportSize({ width: 1440, height: 900 })
  window.banda("act", "terminal.new")
  const screen = card.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  await page.keyboard.type("sleep 300")
  await page.keyboard.press("Enter")
  await expect(card.getByRole("tab", { name: /sleep/ })).toBeVisible()
  await composer.click()
  await sized(window, 700, 800)
  await expect(sidebar).toBeHidden()

  // The list comes under a menu, whose button it covers.
  await card.getByRole("button", { name: /^Mode:/ }).click()
  await expect(page.getByRole("menu")).toBeVisible()
  window.banda("act", "sidebar.show")
  await expect(sidebar).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(page.getByRole("menu")).toBeHidden()
  await expect(list).toBeFocused()

  const overview = page.getByRole("dialog", { name: /^Overview/ })
  for (const back of ["Escape", "Alt+O"]) {
    await page.keyboard.press("Alt+O")
    await expect(overview).toBeVisible()
    await page.keyboard.press(back)
    await expect(overview).toBeHidden()
    await expect(list).toBeFocused()
  }

  await cardOf(sidebar, "hello").click({ button: "right" })
  await page.getByRole("menuitem", { name: /^Archive/ }).click()
  const ask = page.getByRole("dialog", { name: "Close this Pane?" })
  await expect(ask.getByRole("button", { name: /^Close/ })).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(ask).toBeHidden()
  await expect(list).toBeFocused()
})

test("in a narrow window Settings keeps the keys and stays as the list under it comes and goes, and a Task picked or begun there takes it away (#4838)", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await cardTask(window)
  const sidebar = sidebarOf(page)
  await sized(window, 700, 800)
  await expect(sidebar).toBeHidden()
  await composer.click()
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  const open = async () => {
    window.banda("act", "settings.open")
    await expect.poll(inSettings).toBe(true)
  }
  const inSettings = () =>
    settings
      .evaluateAll(([one]) => one?.contains(document.activeElement))
      .then(Boolean)
  const toggled = async (shown: boolean) => {
    await page.keyboard.press("Alt+A")
    await expect(sidebar).toBeVisible({ visible: shown })
    await page.waitForTimeout(200)
  }
  await open()
  await toggled(true)
  await toggled(false)
  expect(await inSettings()).toBe(true)
  await page.keyboard.press("Escape")
  await expect(settings).toBeHidden()
  await expect(composer).toBeFocused()

  // The list first, then Settings over it.
  await toggled(true)
  await open()
  await toggled(false)
  expect(await inSettings()).toBe(true)

  // Asked for in the list under it, the Task in front takes it away.
  // Settings lies over the card.
  await toggled(true)
  await cardOf(sidebar, "hello").dispatchEvent("click")
  await expect(settings).toBeHidden()
  await expect(composer).toBeFocused()

  // So does Enter on it, from the list the keys are given to.
  await open()
  await toggled(true)
  await toggled(false)
  await page.keyboard.press("Alt+L")
  await expect(sidebar.getByRole("listbox")).toBeFocused()
  await page.keyboard.press("Enter")
  await expect(settings).toBeHidden()
  await expect(composer).toBeFocused()

  // So does a new Task, whose Pane only comes, though the one before it
  // had left Settings the keys.
  await open()
  await toggled(true)
  await toggled(false)
  expect(await inSettings()).toBe(true)
  await page.keyboard.press("Alt+N")
  await expect(settings).toBeHidden()
})

test("in a narrow window what a key opens over the list is seen: a new Task, a terminal, a Pane that comes back; one an Agent opens beside leaves the list there (#4870)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  await sized(window, 700, 800)
  await expect(sidebar).toBeHidden()
  const listed = async () => {
    await page.keyboard.press("Alt+A")
    await expect(list).toBeFocused()
  }

  // An Agent's Pane comes beside its Task, under the list.
  await listed()
  await window.asWindow("workspaces.open", {
    project: projectId(window, "Work"),
    kind: "files.tree",
    args: {},
  })
  await page.waitForTimeout(500)
  await expect(list).toBeFocused()

  const screen = card.getByRole("region", { name: "Terminal screen" })
  await page.keyboard.press("Control+Alt+Enter")
  await expect(sidebar).toBeHidden()
  await expect(screen).toBeVisible()
  await expect(screen).toHaveAttribute("data-state", "running")
  await page.keyboard.press("Alt+W")
  await expect(screen).toBeHidden()

  // One whose key closes it, in front under the list, is seen first.
  const diff = card.getByRole("region", { name: "Diff", exact: true })
  await page.keyboard.press("Alt+D")
  await expect(diff).toBeVisible()
  await listed()
  await page.keyboard.press("Alt+D")
  await expect(sidebar).toBeHidden()
  await expect(diff).toBeVisible()
  // Zoomed, no list lies over it: its key closes it at once.
  await listed()
  await page.keyboard.press("Alt+Shift+KeyF")
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+D")
  await expect(diff).toHaveCount(0)
  await expect(sidebar).toBeHidden()

  // Closed, it comes back, as a terminal, whose program ended, does not.
  await listed()
  await page.keyboard.press("Control+Shift+KeyT")
  await expect(sidebar).toBeHidden()
  await expect(diff).toBeVisible()

  for (const key of ["Alt+N", "Alt+Enter"]) {
    await listed()
    await page.keyboard.press(key)
    await expect(sidebar).toBeHidden()
    await expect(
      card.getByRole("textbox", { name: /^Message to/ })
    ).toBeFocused()
  }

  // Over the list, Settings goes with it.
  await listed()
  window.banda("act", "settings.open")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await expect(settings).toBeVisible()
  await page.keyboard.press("Alt+N")
  await expect(settings).toBeHidden()
  await expect(sidebar).toBeHidden()
})
