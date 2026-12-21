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

import { expect, test } from "@playwright/test"
import {
  addWork,
  call,
  countNotes,
  finish,
  leaveSidebar,
  openTask,
  pickerOf,
  placeOf,
  send,
  sidebarOf,
  startWindow,
  threadNamed,
  toastsOf,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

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

test("the Task behind the one on screen still calls with a sound and a toast (ADR 0087, decision 9)", async () => {
  window = await startWindow()
  const first = await tasks(window, "wait a")
  await send(window, "hello b")
  const second = await openTask(window.page, "hello b")
  await expect(second).toBeInViewport()
  await expect(first).not.toBeInViewport()
  await leaveSidebar(window.page)
  await toastedOutOfView(window, "wait a", ["hello b"])
})
