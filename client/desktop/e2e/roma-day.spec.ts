/**
 * Roma's day, as he works it: ten Agents in a row in one Project, the
 * Flow, Solo, Laters, Alt+U with the Sidebar hidden, keys pressed faster
 * than the Window draws. A net under the Window's split (ADR 0087): each
 * test holds what the Person sees today, so a move that changes it fails
 * here first. Two hold sight (ADR 0087, decision 9): an Agent that
 * finishes scrolled out of view, or behind the Group Solo fills the
 * screen with, gets its toast. One on screen gets none, in window.spec.ts.
 * What the new window has too starts it (#2742): Alt+U and the Laters.
 *
 * An Agent whose first message says "wait" works until the test ends its
 * turn, so what calls and when is the test's to say, never a clock's.
 */
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  addWork,
  call,
  countNotes,
  finish,
  firstThread,
  FREE,
  fromLeft,
  layoutOf,
  leaveSidebar,
  newTile,
  ON_SCREEN,
  openTask,
  openTerminal,
  pickerOf,
  placeOf,
  pressAtOnce,
  send,
  sharesOf,
  shownOf,
  sidebarOf,
  startWindow,
  TEN_KEYS,
  textOf,
  threadNamed,
  toastsOf,
  widths,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** Columns half the Strip wide, whatever Banda's default. */
const HALVES = widths('default = "1/2"')

/** The Flow's button, on the bar beside the workspaces (ADR 0098,
 * decision 20). */
const flowOf = (page: Page) =>
  page.getByRole("banner").getByRole("button", { name: /^Flow: / })

/**
 * Sends `text` from the message `box`: the first message of its Thread,
 * which then names it. One that says "wait" starts a turn that goes on;
 * any other is answered, and its turn ends while the Person looks at it,
 * so it calls no one and makes no sound.
 */
async function say(window: Window, box: Locator, text: string) {
  const { page } = window
  await box.fill(text)
  await box.press("Enter")
  const thread = page.getByRole("region", { name: text, exact: true })
  if (text.includes("wait")) {
    await expect(thread.getByText("Waiting.")).toBeVisible()
    return thread
  }
  await expect(thread.getByText(`You said: ${text}`)).toBeVisible()
  // Its turn is over in the engine, and the Window took it in, seen: its
  // card's Mark has the open look (ADR 0099).
  await expect.poll(() => threadNamed(window, text)?.latest?.state).toBe("done")
  const row = sidebarOf(page).getByRole("option", { name: new RegExp(text) })
  await expect(row.getByRole("img", { name: "Open" })).toBeVisible()
  return thread
}

/** An Agent in the Project in front: a New Thread, started with `text`. */
async function startAgent(window: Window, text: string) {
  await window.page.keyboard.press("Alt+Enter")
  const box = window.page
    .getByRole("region", { name: "New Task" })
    .getByRole("textbox", { name: "Message to Fake AI" })
  await expect(box).toBeFocused()
  return say(window, box, text)
}

/** Agents in the Project "Work", one a Thread started with each of
 * `texts`, in their order; the last is in front. */
async function agents(window: Window, ...texts: string[]) {
  const { composer: box } = await firstThread(window.page)
  const threads = [await say(window, box, texts[0])]
  for (const text of texts.slice(1))
    threads.push(await startAgent(window, text))
  return threads
}

/** Tasks of Work in the new window, one started with each of `texts`, in
 * their order, and the last open, seen: its card. */
async function tasks(window: Window, ...texts: string[]) {
  await addWork(window)
  for (const text of texts) await send(window, text)
  const card = await openTask(window.page, texts.at(-1)!)
  await expect(card).toHaveAttribute("data-focused", "true")
  await leaveSidebar(window.page)
  return card
}

/** Picks the Flow `name` in its menu, which Esc then closes. */
async function pickFlow(page: Page, name: "Free" | "Row" | "Solo") {
  await flowOf(page).click()
  await page
    .getByRole("menuitemradio", { name: new RegExp(`^${name}`) })
    .click()
  await page.keyboard.press("Escape")
  await expect(page.getByRole("menuitemradio")).toHaveCount(0)
  await expect(flowOf(page)).toHaveAccessibleName(`Flow: ${name}`)
}

/**
 * The Agent at work in the Thread named `title`, out of sight on the
 * workspace on screen, finishes: it calls with its sound and its toast,
 * as an Agent on another workspace does (ADR 0087, decision 9). Its toast's
 * region and its "Done" are pinned for that one, in window.spec.ts.
 */
async function toastedOutOfView(
  window: Window,
  title: string,
  others: string[]
) {
  const { page } = window
  const done = (one: string) =>
    sidebarOf(page)
      .getByRole("option", { name: new RegExp(one) })
      .getByRole("img", { name: "Done" })
  // The other Agents chimed as their turns ended, and a chime within
  // 1.5 s of the one before plays not at all (QUIET_FOR in
  // platform/notifications/pane/src/sound.ts): once their turns are done,
  // that much time goes by before this one ends.
  for (const other of others)
    await expect
      .poll(() => threadNamed(window, other)?.latest?.state)
      .toBe("done")
  await page.waitForTimeout(1_600)
  const notes = await countNotes(page)
  finish(window, title)
  await expect(done(title)).toBeVisible()
  await expect.poll(notes).toBeGreaterThan(0)
  // Its own toast, or the joined one it is in.
  await expect(
    toastsOf(page).getByRole("listitem").filter({ hasText: title })
  ).toContainText("Done")
}

test("the Flow is picked on the bar, after the workspaces: free and the row are kept in tiling.toml, Solo is this window's own and writes nothing, and Alt+Shift+M goes between the row and solo (ADR 0079, ADR 0098, ADR 0127)", async () => {
  window = await startWindow({ old: true })
  const { page, dir } = window
  await firstThread(page)
  const flow = flowOf(page)
  const file = join(dir, "config/tiling.toml")
  const written = () => textOf(file).match(/^flow = "(\w+)"$/m)?.[1]
  // The row is the default, and nothing is written for it.
  await expect(flow).toHaveAccessibleName("Flow: Row")
  expect(written()).toBeUndefined()
  // It stands on the bar's left, after the workspaces, and the sidebar's
  // header has it no more: it arranges the desk, not the list.
  const left = page
    .getByRole("banner")
    .locator('[data-part="left"] > [data-widget]')
  await expect
    .poll(() =>
      left.evaluateAll((all) =>
        all.map((one) => one.getAttribute("data-widget"))
      )
    )
    .toEqual(["workspaces.list", "window.flow"])
  await expect(
    sidebarOf(page).getByRole("button", { name: /^Flow: / })
  ).toHaveCount(0)

  // Its menu names the three, in the prototype's words for Free and in
  // ADR 0102's for the row and solo, and in the row offers Arrange by
  // Project (ADR 0102, decision 9); a pick draws its icon, and Esc closes
  // the menu.
  const arrange = page.getByRole("menuitem", { name: "Arrange by Project" })
  await flow.click()
  await expect(page.getByRole("menuitemradio")).toHaveText([
    /^Free\s*Windows stay where you put them/,
    /^Row\s*Each Project on its own workspace/,
    /^Solo\s*What has the focus, the whole screen wide/,
  ])
  await expect(arrange).toBeVisible()
  await page.keyboard.press("Escape")
  // Solo is this device's view: nothing is written for it (ADR 0127,
  // decision 3; view.spec.ts holds a second window to it).
  await pickFlow(page, "Solo")
  expect(written()).toBeUndefined()

  // Alt+Shift+M goes from solo to the row, and back, and writes nothing.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flow).toHaveAccessibleName("Flow: Row")
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flow).toHaveAccessibleName("Flow: Solo")
  expect(written()).toBeUndefined()

  // Free is how the engine places: it is written. From free, the key
  // goes to solo, which takes the row with it; free's menu offers no
  // Arrange.
  await pickFlow(page, "Free")
  await expect.poll(written).toBe("free")
  await flow.click()
  await expect(page.getByRole("menuitemradio")).toHaveCount(3)
  await expect(arrange).toHaveCount(0)
  await page.keyboard.press("Escape")
  await expect(page.getByRole("menuitemradio")).toHaveCount(0)
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flow).toHaveAccessibleName("Flow: Solo")
  await expect.poll(written).toBe("row")
})

test("in the row and solo the Flow menu's Arrange by Project takes each Pane to its Project's workspace (ADR 0102, decision 9)", async () => {
  window = await startWindow({ old: true, files: FREE })
  const { page } = window
  await firstThread(page)
  const workspaces = page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: /^Workspace \d/ })
  const arrange = page.getByRole("menuitem", { name: "Arrange by Project" })
  // Free put Work's New Thread on a workspace of no Project, and the row
  // leaves it there.
  await expect(workspaces).toHaveText(["1"])
  await pickFlow(page, "Row")
  await expect(workspaces).toHaveText(["1"])

  // The menu's Arrange takes it to Work's workspace, the focus with it,
  // and the free one, emptied, goes.
  await flowOf(page).click()
  await arrange.click()
  await expect(page.getByRole("menuitemradio")).toHaveCount(0)
  await expect(workspaces).toHaveText(["W"])

  // Solo's menu offers it too.
  await pickFlow(page, "Solo")
  await flowOf(page).click()
  await expect(arrange).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(arrange).toHaveCount(0)
})

test("a new Thread asked for on an empty workspace no Project owns opens there, in free as in solo (ADR 0065, ADR 0079; ADR 0134, decision 6)", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  await agents(window, "hello a")
  const numbers = page.getByRole("navigation", { name: "Workspaces" })
  const current = numbers.locator("[aria-current]:not([inert])")
  const threads = page
    .locator(`${ON_SCREEN} [data-strip]`)
    .getByRole("textbox", { name: "Message to Fake AI" })
  await expect(current).toHaveText("W")

  // Free, picked in the menu: from an empty workspace, the new Thread
  // stays there.
  await pickFlow(page, "Free")
  await page.getByRole("button", { name: "New workspace" }).click()
  await expect(current).toHaveText("")
  await page.keyboard.press("Alt+Enter")
  await expect(current).toHaveText("2")
  await expect(threads).toHaveCount(1)

  // Solo places as the row does: from an empty workspace no Project owns,
  // the new Thread stays there too, not on its Project's.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(flowOf(page)).toHaveAccessibleName("Flow: Solo")
  await page.getByRole("button", { name: "New workspace" }).click()
  await expect(current).toHaveText("")
  await page.keyboard.press("Alt+Enter")
  await expect(current).toHaveText("3")
  await expect(threads).toHaveCount(1)
})

test("in solo every Agent is the whole screen wide at once, and the Strip scrolls from one to the next (ADR 0079)", async () => {
  window = await startWindow({ old: true, files: HALVES })
  const { page } = window
  const [a, b, c] = await agents(window, "hello a", "hello b", "hello c")
  const shares = () => sharesOf(a, b, c)
  // In the row each Agent takes half the Strip; the last is in front.
  await expect.poll(shares).toEqual([50, 50, 50])
  await expect(c).toHaveAttribute("data-focused", "true")

  // Solo: every Agent fills the screen, not only the one in front.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect.poll(shares).toEqual([100, 100, 100])
  await expect(c).toBeInViewport({ ratio: 0.99 })

  // The focus past its Group's edge scrolls to the next Agent, already
  // as wide: nothing grows or shrinks.
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(b).toHaveAttribute("data-focused", "true")
  await expect(b).toBeInViewport({ ratio: 0.99 })
  expect(await shares()).toEqual([100, 100, 100])
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(a).toHaveAttribute("data-focused", "true")
  await expect(a).toBeInViewport({ ratio: 0.99 })
  expect(await shares()).toEqual([100, 100, 100])

  // Alt+M shows the row for a while, the focus where it was, and again
  // goes back to solo: the window's own, as solo is.
  await page.keyboard.press("Alt+KeyM")
  await expect.poll(shares).toEqual([50, 50, 50])
  await expect(a).toHaveAttribute("data-focused", "true")
  await page.keyboard.press("Alt+KeyM")
  await expect.poll(shares).toEqual([100, 100, 100])

  // Back to the row, the room comes back.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect.poll(shares).toEqual([50, 50, 50])
})

test("in solo the focus past a Group's edge shows the next Group whole, from its first column, and Alt+R leaves an Agent alone the screen wide as it is (ADR 0102, decision 8)", async () => {
  window = await startWindow({ old: true, files: HALVES })
  const { page } = window
  const [a, b] = await agents(window, "hello a", "hello b")
  // A terminal opened at b by a key opens beside its Group (ADR 0134,
  // decision 2), and the Person puts it into the Group, right of b, as a
  // drag does; a new Agent comes last, a Group of its own.
  const screen = await openTerminal(page)
  const terminal = page.locator("section[data-tile]").filter({ has: screen })
  const groupOf = (tile: Locator) =>
    tile.evaluate(
      (element) => element.closest<HTMLElement>("[data-column]")!.dataset.group
    )
  expect(await groupOf(terminal)).not.toBe(await groupOf(b))
  const [pane, lead] = await Promise.all(
    [terminal, b].map((tile) => tile.getAttribute("data-tile"))
  )
  const place = { to: "group", pane: lead }
  // As the window itself: at a door, the tab's own arrangement.
  await window.asWindow("workspaces.move_pane", { pane, place })
  await expect.poll(() => groupOf(terminal)).toBe(await groupOf(b))
  const c = await startAgent(window, "hello c")
  expect(await groupOf(c)).not.toBe(await groupOf(b))
  const shown = () =>
    Promise.all([a, b, terminal, c].map((one) => shownOf(page, one)))

  // Solo: the Agent in front fills the screen.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect(c).toHaveAttribute("data-focused", "true")
  await expect.poll(shown).toEqual([0, 0, 0, 100])

  // Past its edge, into the last column of b's Group: that Group shows
  // whole, from b, and nothing of the Agents beside it.
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(terminal).toHaveAttribute("data-focused", "true")
  await expect.poll(shown).toEqual([0, 100, 100, 0])
  await expect.poll(() => fromLeft(page, b)).toBeLessThan(3)
  // Inside the Group, nothing moves.
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(b).toHaveAttribute("data-focused", "true")
  expect(await shown()).toEqual([0, 100, 100, 0])
  await page.keyboard.press("Alt+ArrowLeft")
  await expect(a).toHaveAttribute("data-focused", "true")
  await expect.poll(shown).toEqual([100, 0, 0, 0])
  // From the left, into its first column, the Group shows whole too.
  await page.keyboard.press("Alt+ArrowRight")
  await expect(b).toHaveAttribute("data-focused", "true")
  await expect.poll(shown).toEqual([0, 100, 100, 0])
  await page.keyboard.press("Alt+ArrowRight")
  await page.keyboard.press("Alt+ArrowRight")
  await expect(c).toHaveAttribute("data-focused", "true")
  await expect.poll(shown).toEqual([0, 0, 0, 100])

  // Alt+R on the Agent that fills the screen alone shows nothing, and
  // does nothing: back in the row it is as wide as it was.
  await page.keyboard.press("Alt+KeyR")
  await page.keyboard.press("Alt+KeyR")
  expect(await sharesOf(c)).toEqual([100])
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect.poll(() => sharesOf(a, c)).toEqual([50, 50])
})

test("ten Agents of a Project work side by side on its workspace, and a pick brings one to the Strip's left, filled in solo (ADR 0065, ADR 0079)", async () => {
  window = await startWindow({ old: true, files: HALVES })
  const { page } = window
  const names = "one two three four five six seven eight nine ten"
    .split(" ")
    .map((n) => `wait ${n}`)
  const threads = await agents(window, ...names)
  const [one, , , , five, six, , , , ten] = threads

  // One workspace holds them all, the Project's, in the order they
  // started, each a Group of its own; all ten at work at once.
  const numbers = page.getByRole("navigation", { name: "Workspaces" })
  const workspaces = numbers.getByRole("button", { name: /^Workspace \d/ })
  await expect(workspaces).toHaveText(["W"])
  const ids = await Promise.all(threads.map((t) => t.getAttribute("data-tile")))
  expect(await layoutOf(page)).toEqual(ids.map((id) => [id]))
  const plates = page.locator(`${ON_SCREEN} [data-group-plate]`)
  const groups = await plates.evaluateAll((all) =>
    all.map((plate) => plate.getAttribute("data-group-plate"))
  )
  expect(new Set(groups).size).toBe(10)
  const sidebar = sidebarOf(page)
  const rows = sidebar.locator("[data-row]")
  // Nothing waits for the Person: the Working shelf shows the first six,
  // and "+ 4 more" the rest (ADR 0098, decision 3).
  await expect(sidebar.getByText("Nothing waits for you")).toBeVisible()
  await expect(rows).toHaveCount(6)
  await sidebar.getByRole("option", { name: "+ 4 more" }).click()
  await expect(rows).toHaveCount(10)
  await expect(rows.getByRole("img", { name: "Working" })).toHaveCount(10)
  // Each Group's plate takes its Agent's state: at work, all ten.
  await expect
    .poll(() =>
      plates.evaluateAll((all) =>
        all.map((plate) => plate.getAttribute("data-state"))
      )
    )
    .toEqual(Array(10).fill("working"))

  // The last is in front; the first is far out of view, and a pick in the
  // sidebar list brings it to the Strip's left. The others keep their
  // order.
  await expect(ten).toHaveAttribute("data-focused", "true")
  await expect(one).not.toBeInViewport()
  const row = (name: string) =>
    sidebar.getByRole("option", { name: new RegExp(name) })
  await row("wait one").click()
  await expect(one).toHaveAttribute("data-focused", "true")
  await expect.poll(() => fromLeft(page, one)).toBeLessThan(3)
  await row("wait five").click()
  await expect(five).toHaveAttribute("data-focused", "true")
  await expect.poll(() => fromLeft(page, five)).toBeLessThan(3)
  expect(await layoutOf(page)).toEqual(ids.map((id) => [id]))

  // In solo every Agent is the screen wide; the focus and a pick scroll
  // to one.
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect.poll(() => sharesOf(five, six)).toEqual([100, 100])
  await page.keyboard.press("Alt+ArrowRight")
  await expect(six).toHaveAttribute("data-focused", "true")
  await expect(six).toBeInViewport({ ratio: 0.99 })
  await row("wait one").click()
  await expect(one).toHaveAttribute("data-focused", "true")
  await expect.poll(() => sharesOf(one, six)).toEqual([100, 100])
  await expect(one).toBeInViewport({ ratio: 0.99 })
})

test("with the Sidebar hidden, Alt+U goes down what calls in the sidebar list's order, the counts in the bar's middle say whose turn it is and who works, and the small inbox they open lists the calls in that order (ADR 0079, ADR 0087, ADR 0098 decision 22)", async () => {
  window = await startWindow()
  const { page } = window
  await tasks(window, "wait a", "wait b", "wait c", "hello d")
  const [a, b, c] = ["wait a", "wait b", "wait c"].map((title) =>
    page.getByRole("region", { name: title, exact: true })
  )
  const bar = page.getByRole("banner")
  const count = bar.locator("[data-widget='sidebar.counts'] button")
  const logo = bar.getByRole("button", { name: /^Banda(:|$)/ })
  await page.keyboard.press("Alt+KeyA")
  await expect(sidebarOf(page)).toBeHidden()
  // Nothing calls: the counts say who works, the logo that they work.
  await expect(logo).toHaveAccessibleName("Banda: Working")
  await expect(count).toHaveAccessibleName("3 at work")

  // They finish one after another.
  finish(window, "wait a")
  await expect(count).toHaveAccessibleName("1 done · 2 at work")
  finish(window, "wait b")
  await expect(count).toHaveAccessibleName("2 done · 1 at work")
  finish(window, "wait c")
  await expect(count).toHaveAccessibleName("3 done")
  await expect(logo).toHaveAccessibleName("Banda: Done")

  // The small inbox goes in the sidebar list's order, the one order of
  // what calls (ADR 0087, decision 8): Your turn oldest first, so no one
  // waits forever (ADR 0098, decision 3).
  await count.click()
  const inbox = page.getByRole("dialog", { name: "Inbox" })
  await expect(inbox.getByRole("option")).toHaveText([
    /wait a/,
    /wait b/,
    /wait c/,
  ])
  await page.keyboard.press("Escape")
  await expect(inbox).toBeHidden()

  // Alt+U takes the next below, as the sidebar list orders them though it
  // is hidden: down the small inbox's list.
  await page.keyboard.press("Alt+KeyU")
  await expect(a).toHaveAttribute("data-focused", "true")
  await expect(count).toHaveAccessibleName("2 done")
  await page.keyboard.press("Alt+KeyU")
  await expect(b).toHaveAttribute("data-focused", "true")
  await expect(count).toHaveAccessibleName("1 done")

  // A card of the small inbox goes there too, by Enter.
  await count.click()
  await expect(inbox.getByRole("listbox")).toBeFocused()
  await page.keyboard.press("Enter")
  await expect(c).toHaveAttribute("data-focused", "true")
  await expect(inbox).toBeHidden()
  await expect(count).toHaveCount(0)
  await expect(logo).toHaveAccessibleName("Banda")
})

test("Alt+Z puts the Thread in front off until the time typed, its Pane closes, Undo wakes it, and so do Wake on its card, in its menu and on its picker (ADR 0074)", async () => {
  window = await startWindow()
  const { page } = window
  const b = await tasks(window, "hello a", "hello b")
  const sidebar = sidebarOf(page)
  const toasts = toastsOf(page)
  const picker = pickerOf(page)
  const row = sidebar.getByRole("option", { name: /hello b/ })
  // Later is a section of its own, drawn only with something in it, its
  // Tasks folded until a click.
  const later = placeOf(sidebar, "Later")
  const slept = later.filter({ hasText: "hello b" })
  await expect(later).toHaveCount(0)

  // Its line's Task menu has Later…, which opens the same picker; Esc
  // leaves it awake.
  const menu = page.getByRole("menu", { name: "Task menu" })
  await row.click({ button: "right" })
  await menu.getByRole("menuitem", { name: /^Later…/ }).click()
  await expect(picker).toContainText("hello b")
  await page.keyboard.press("Escape")
  await expect(picker).toBeHidden()
  await expect(b).toBeVisible()

  // The picker names the Thread, and reads what is typed as a time.
  await page.keyboard.press("Alt+KeyZ")
  await expect(picker).toContainText("hello b")
  const field = picker.getByRole("textbox", { name: "When it comes back" })
  await expect(field).toBeFocused()
  // A Thread done is not at work: it waits for no turn's end.
  await expect(picker).not.toContainText("When it's done")
  await field.fill("2h")
  await expect(picker).toContainText("in 2h")
  await field.press("Enter")

  // Its Pane closes, a toast says until when, and Later counts it. A time
  // past midnight reads with its weekday (`clock`).
  await expect(picker).toBeHidden()
  await expect(b).toBeHidden()
  const until = toasts.getByText(/^Later, until (\S+ )?\d/)
  await expect(until).toBeVisible()
  // A toast goes after a few seconds, but not under the pointer: Undo
  // stays there to click.
  await until.hover()
  await expect(later).toHaveText(["Later · 1"])
  await expect(row).toBeHidden()

  // Undo wakes it: back in the list, its Pane still closed.
  await toasts.getByRole("button", { name: "Undo" }).click()
  await expect(row).toBeVisible()
  await expect(later).toHaveCount(0)
  await expect(b).toBeHidden()

  // Put off from its menu: Later, unfolded, lists it with when it wakes,
  // by the clock, and its card's Wake brings it back to where it was.
  await leaveSidebar(page)
  const putOff = async () => {
    await row.click({ button: "right" })
    await menu.getByRole("menuitem", { name: /^Later…/ }).click()
    await expect(field).toBeFocused()
    await field.fill("45m")
    await field.press("Enter")
    await leaveSidebar(page)
    await expect(later.first()).toHaveText("Later · 1")
  }
  await putOff()
  await expect(row).toBeHidden()
  await later.first().click()
  await expect(slept).toContainText(/\d:\d\d/)
  const wake = sidebar
    .locator("[data-row]")
    .filter({ hasText: "hello b" })
    .locator('[data-act="wake"]')
  await row.hover()
  await wake.click()
  // Its button goes from under the pointer, which then stands on the card:
  // a pointer gone in that same moment leaves the list still.
  await expect(wake).toHaveCount(0)
  await page.waitForTimeout(100)
  await leaveSidebar(page)
  await expect(later).toHaveCount(0)
  await expect(row).not.toContainText(/\d:\d\d/)

  // So does its menu's Wake now: Later stays unfolded.
  await putOff()
  await expect(slept).toContainText(/\d:\d\d/)
  await row.click({ button: "right" })
  await menu.getByRole("menuitem", { name: "Wake now" }).click()
  await leaveSidebar(page)
  await expect(later).toHaveCount(0)
  await expect(row).not.toContainText(/\d:\d\d/)

  // Opened while it sleeps, its picker wakes it too: its first line is
  // Wake now, so Z then Enter does it.
  await putOff()
  await row.click()
  await expect(b).toBeVisible()
  await page.keyboard.press("Alt+KeyZ")
  await expect(picker.getByRole("option").first()).toContainText("Wake now")
  await field.press("Enter")
  await expect(picker).toBeHidden()
  await leaveSidebar(page)
  await expect(later).toHaveCount(0)
  await expect(row).not.toContainText(/\d:\d\d/)
})

test("a Thread at work put off until it's done comes back as its turn ends, with a toast that opens it (ADR 0074)", async () => {
  window = await startWindow()
  const { page } = window
  const a = await tasks(window, "wait a")
  const sidebar = sidebarOf(page)
  const toasts = toastsOf(page)
  const row = sidebar.getByRole("option", { name: /wait a/ })
  const later = placeOf(sidebar, "Later")

  // At work, it may sleep until its turn ends.
  await page.keyboard.press("Alt+KeyZ")
  await pickerOf(page).getByText("When it's done").click()
  await expect(a).toBeHidden()
  await expect(toasts.getByText("Later, until it's done")).toBeVisible()
  await later.first().click()
  await expect(row).toContainText("when done")
  await leaveSidebar(page)

  // Its turn ends. A word from its Person would wake it by itself (ADR
  // 0074, decision 3), so the turn is stopped from outside: any end of it
  // wakes it.
  const { turn } = threadNamed(window, "wait a")!.latest!
  call(window, "agents.stop", { turn })
  // It woke by itself, calling for nothing: a toast says so, and its row
  // is back in the list with a clock.
  const woke = toasts
    .getByRole("listitem")
    .filter({ hasText: "Woke from Later" })
  await expect(woke).toContainText("wait a")
  await expect(later).toHaveCount(0)
  await expect(row.getByRole("img", { name: "Woke" })).toBeVisible()

  // Open goes there, and the clock goes once its Person looks: its host
  // keeps that they saw it, for every window and machine (ADR 0096).
  await woke.getByRole("button", { name: "Open" }).click()
  await expect(a).toHaveAttribute("data-focused", "true")
  await expect(row.getByRole("img", { name: "Woke" })).toBeHidden()
  await expect
    .poll(() => threadNamed(window, "wait a")!.later?.woke_seen)
    .toBe("seen")
})

test("ten tiling keys pressed faster than the Window draws land in order, each on what the one before did", async () => {
  window = await startWindow({ old: true, files: FREE })
  const { page } = window
  // The keys go to the Window once the New Thread has the focus.
  const { composer: box } = await firstThread(page)
  await expect(box).toBeFocused()
  for (let n = 1; n <= 3; n++) await newTile(page)
  // The New Thread, a Group of its own, then three launchers.
  const [[thread], [one], [two], [three]] = await layoutOf(page)

  // A Pane opened, moved first, the focus beside it, the Group moved
  // last, the first Pane closed, so the focus goes back to the Group
  // (ADR 0135, decision 7), which is last and moves right no further,
  // the focus left, that one moved first. The ten go in at once, in one task of the
  // page, as the Window's keys hear them: each lands before the one
  // before is drawn, however fast the machine.
  await pressAtOnce(page, TEN_KEYS)

  await expect
    .poll(() => layoutOf(page))
    .toEqual([[three], [one], [two], [thread]])
  await expect(page.locator(`[data-tile="${three}"]`)).toHaveAttribute(
    "data-focused",
    "true"
  )
})

test("an Agent that finishes scrolled out of view on its workspace gets its toast (ADR 0087, decision 9)", async () => {
  window = await startWindow({ old: true, files: HALVES })
  const [a] = await agents(window, "wait a", "hello b", "hello c", "hello d")
  // In the row the Strip follows the last Agent: the first is out of view,
  // on the workspace on screen.
  await expect(a).not.toBeInViewport()
  await toastedOutOfView(window, "wait a", ["hello b", "hello c", "hello d"])
})

test("an Agent that finishes behind the Group that fills the screen in solo gets its toast (ADR 0087, decision 9)", async () => {
  window = await startWindow({ old: true, files: HALVES })
  const { page } = window
  const [a, b] = await agents(window, "wait a", "hello b")
  // In the row both show. In solo each Agent fills the Strip: the one in
  // front from its left edge, and the other past that edge, on the
  // workspace on screen.
  await expect(a).toBeInViewport({ ratio: 0.99 })
  await page.keyboard.press("Alt+Shift+KeyM")
  await expect.poll(() => sharesOf(a, b)).toEqual([100, 100])
  await expect.poll(() => fromLeft(page, b)).toBeLessThan(3)
  await toastedOutOfView(window, "wait a", ["hello b"])
})
