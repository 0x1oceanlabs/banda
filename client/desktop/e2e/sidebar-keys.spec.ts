/**
 * The sidebar by its keys (ADR 0098, decision 13; spec S7b): one list,
 * one Tab stop, whose pick the arrows move while the focus stays on it;
 * S, Z, Enter and U act on the pick, and the pick goes on as a card
 * leaves; Esc goes out one layer a press; the keys are the sidebar's
 * alone, so a terminal and a field type them, and Alt+S, Alt+Z, Alt+U and
 * Alt+A work as they did. The focus never goes to the page. The pick's
 * ring after a key, and none after a click, dark and light, as
 * `sidebar-s7b-*.png`. No key undoes: the Archived toast's Undo takes
 * back what it tells of; S on a card that asks or works says why in a
 * toast, and the pick stays; and the refusal and the Undo, dark and
 * light, as `sidebar-s7c-*.png`.
 *
 * Threads start from outside the Window, as `banda call` starts them: one
 * whose first message says "wait" works until the test ends, any other is
 * answered at once and, unseen, calls its Person.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  call,
  cardTask,
  draftTask,
  GLASS,
  leaveSidebar,
  openTerminal,
  pickerOf,
  send,
  sidebarOf,
  sized,
  startWindow,
  threadNamed,
  toastsOf,
  wallpaper,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** Where the focus is: the list, a Pane, a field or else in the sidebar,
 * somewhere else, or the page itself, which it never is. */
const focusOf = (page: Page) =>
  page.evaluate(() => {
    const at = document.activeElement
    if (!at || at === document.body) return "body"
    if (at.matches('[role="listbox"]')) return "list"
    if (at.closest("[data-tile]")) return "pane"
    if (at.closest('aside[aria-label="Sidebar"]'))
      return at.matches("input, textarea") ? "field" : "sidebar"
    return "elsewhere"
  })

/** Waits until the focus is at `where`. */
const focusIs = (page: Page, where: string) =>
  expect.poll(() => focusOf(page)).toBe(where)

/** The card of the Thread `title` in `scope`: its name starts with it. */
const cardOf = (scope: Locator, title: string) =>
  scope.getByRole("option", { name: new RegExp(`^${title},`) })

/** Waits until `list` has picked the card titled `title`, says so, and
 * names it as its active descendant, with the focus not on the page. */
async function picked(page: Page, list: Locator, title: string) {
  const card = cardOf(list, title)
  await expect(card).toHaveAttribute("aria-selected", "true")
  await expect(list.locator("[data-picked]")).toHaveCount(1)
  await expect(list).toHaveAttribute(
    "aria-activedescendant",
    (await card.getAttribute("id"))!
  )
  expect(await focusOf(page)).not.toBe("body")
}

/** Whether the engine has the Thread `title` seen. */
const seenOf = (window: Window, title: string) =>
  (
    call(window, "agents.tasks") as {
      tasks: { title: string; seen?: string }[]
    }
  ).tasks.find((one) => one.title === title)?.seen

/** The titles the engine has archived, or put off, in the order given. */
const putAway = (window: Window, how: "archived" | "later") =>
  (
    call(window, "agents.tasks") as {
      tasks: { title: string; archived?: object; later?: object }[]
    }
  ).tasks
    .filter((one) => one[how] !== undefined)
    .map((one) => one.title)
    .sort()

/** Waits until the engine has just `titles` archived, or put off. */
const away = (window: Window, how: "archived" | "later", titles: string[]) =>
  expect.poll(() => putAway(window, how)).toEqual([...titles].sort())

/** The sidebar's list focused by its key, and its pick at the card
 * `title`, by the arrows from the top. */
async function pickCard(page: Page, list: Locator, title: string) {
  if ((await focusOf(page)) !== "list") await page.keyboard.press("Alt+KeyL")
  await expect(list).toBeFocused()
  await page.keyboard.press("Home")
  const card = cardOf(list, title)
  for (let at = 0; at < 20; at++) {
    if ((await card.getAttribute("aria-selected")) === "true") break
    const before = await list.getAttribute("aria-activedescendant")
    await page.keyboard.press("ArrowDown")
    await expect(list).not.toHaveAttribute("aria-activedescendant", before!)
  }
  await picked(page, list, title)
}

test("an old sidebar binding keeps Alt+S from archiving only while the list has focus (#5010)", async () => {
  window = await startWindow({
    files: {
      "config/keys.toml": '[binds.sidebar]\n"Alt+S" = "sidebar.tab-working"\n',
    },
  })
  const { page } = window
  const { composer } = await cardTask(window, "call one")
  // Archive must be available before checking which scope takes Alt+S.
  await expect
    .poll(() => threadNamed(window, "call one")?.latest?.state)
    .toBe("done")
  const list = sidebarOf(page).getByRole("listbox")
  await list.focus()
  await expect(list).toBeFocused()
  await page.keyboard.press("Alt+S")
  // The next key must still reach the same card.
  await page.keyboard.press("z")
  await expect(pickerOf(page)).toContainText("call one")
  await page.keyboard.press("Escape")
  await expect(list).toBeFocused()
  await away(window, "archived", [])
  await composer.focus()
  await page.keyboard.press("Alt+S")
  await away(window, "archived", ["call one"])
})

test("triage by keys, ↓ S ↓ Z Enter U: Alt+L goes into the list, the pick goes on as a card leaves, Enter opens the card in its Pane, and the focus is never on the page (ADR 0098, S7b)", async () => {
  test.setTimeout(240_000)
  window = await startWindow()
  const { page } = window
  await draftTask(window)
  const titles = [
    "call one",
    "call two",
    "call three",
    "call four",
    "call five",
  ]
  for (const text of titles) await send(window, text)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  await expect(list.locator("[data-card]")).toHaveCount(5)
  // The acts under the pointer are no Tab stops, and no card is one.
  await expect(list.locator("[data-acts]").first()).toHaveAttribute(
    "aria-hidden",
    "true"
  )

  // Its key goes into the list, one stop, with the ring of a key, and
  // the arrows walk it.
  await pickCard(page, list, "call one")
  await expect(list).toHaveAttribute("data-keyed", "")

  // ↓ moves the pick; S archives it, and the pick goes on to the card
  // below, at once.
  await page.keyboard.press("ArrowDown")
  await picked(page, list, "call two")
  await page.keyboard.press("s")
  await away(window, "archived", ["call two"])
  await expect(cardOf(list, "call two")).toHaveCount(0)
  await picked(page, list, "call three")
  await expect(list).toBeFocused()

  // ↓ and Z: the Later picker opens at the card picked; picked, the card
  // goes, the focus comes back to the list and the pick goes on.
  await page.keyboard.press("ArrowDown")
  await picked(page, list, "call four")
  await page.keyboard.press("z")
  const picker = pickerOf(page)
  await expect(picker).toContainText("call four")
  const when = picker.getByRole("textbox", { name: "When it comes back" })
  await expect(when).toBeFocused()
  await when.fill("2h")
  await when.press("Enter")
  await away(window, "later", ["call four"])
  await expect(cardOf(list, "call four")).toHaveCount(0)
  await expect(list).toBeFocused()
  await picked(page, list, "call five")

  // Enter opens it, and its Pane takes the focus.
  await page.keyboard.press("Enter")
  await focusIs(page, "pane")
  await expect(cardOf(list, "call five")).toHaveAttribute(
    "aria-current",
    "true"
  )
  await expect.poll(() => seenOf(window, "call five")).toBeDefined()

  // Back in the list, as Tab brings it, the pick is the open Thread's;
  // U marks it unread, and the focus stays.
  await list.focus()
  await picked(page, list, "call five")
  await page.keyboard.press("u")
  await expect.poll(() => seenOf(window, "call five")).toBeUndefined()
  await expect(list).toBeFocused()

  // The ends: Home and End go to the first stop, the Arc's line, and to
  // the last, a section's or an open Pane's, and no further.
  const stops = list.getByRole("option")
  await page.keyboard.press("Home")
  await expect(stops.first()).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("ArrowUp")
  await expect(stops.first()).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("End")
  await expect(stops.last()).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("ArrowDown")
  await expect(stops.last()).toHaveAttribute("aria-selected", "true")

  // Esc gives the focus back to the Pane in focus; coming back, the pick
  // is the open Task's, wherever the keys left it.
  await page.keyboard.press("Escape")
  await focusIs(page, "pane")
  await page.keyboard.press("Alt+KeyL")
  await picked(page, list, "call five")
})

test("Esc goes out one layer a press: the picker, the title's field, the sidebar in a narrow window's place, then back to the Pane in focus; a field types the sidebar's letters (ADR 0098, S7b)", async () => {
  test.setTimeout(240_000)
  window = await startWindow()
  const { page } = window
  await draftTask(window)
  for (const text of ["call one", "call two"]) await send(window, text)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  await cardOf(list, "call one").click()
  await focusIs(page, "pane")
  await list.focus()
  await picked(page, list, "call one")

  // 1, a popup: the Later picker goes, the card stays, and the focus is
  // the list's again.
  await page.keyboard.press("z")
  const picker = pickerOf(page)
  await expect(picker).toContainText("call one")
  await page.keyboard.press("Escape")
  await expect(picker).toBeHidden()
  await expect(list).toBeFocused()
  await picked(page, list, "call one")
  await away(window, "later", [])

  // 2, the title's field, opened by F2 in the card: it types the
  // sidebar's letters and digits, and Esc leaves the old title.
  await page.keyboard.press("F2")
  const field = sidebar.getByRole("textbox", { name: "Title" })
  await expect(field).toBeFocused()
  await page.keyboard.type("szu 12/")
  await expect(field).toHaveValue("szu 12/")
  await away(window, "archived", [])
  await page.keyboard.press("Escape")
  await expect(field).toBeHidden()
  await expect(cardOf(list, "call one")).toBeVisible()
  await expect(list).toBeFocused()
  await expect(sidebar).toBeVisible()

  // Settings covers the card. The wide list stays usable beside it, and
  // both controls give the keys back there without closing Settings (#5043).
  window.banda("act", "settings.open")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await expect(settings).toBeVisible()
  await expect
    .poll(() =>
      settings.evaluate((root) => root.contains(document.activeElement))
    )
    .toBe(true)
  await list.focus()
  await page.keyboard.press("z")
  await expect(picker).toContainText("call one")
  await page.keyboard.press("Escape")
  await expect(picker).toBeHidden()
  await expect(list).toBeFocused()
  await page.keyboard.press("F2")
  await expect(field).toBeFocused()
  await page.keyboard.press("Escape")
  await expect(field).toBeHidden()
  await expect(list).toBeFocused()
  await expect(settings).toBeVisible()
  await settings.focus()
  await page.keyboard.press("Escape")
  await expect(settings).toBeHidden()
  await list.focus()

  // 3, check mode, and 4, the search, went with the sidebar's own (Roma,
  // 2026-11-12 and 2026-11-14). 6, docked: back to the Pane in focus, the
  // sidebar stays.
  await page.keyboard.press("Escape")
  await focusIs(page, "pane")
  await expect(sidebar).toBeVisible()

  // 5, in the card's place in a narrow window: Alt+A shows it; Esc in it
  // hides it, and the Pane has the focus.
  await sized(window, 700, 800)
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await list.focus()
  await page.keyboard.press("Escape")
  await expect(sidebar).toBeHidden()
  await focusIs(page, "pane")
})

test("the sidebar's keys are its own: a terminal and the menu's search type them, and Alt+S, Alt+Z, Alt+U and Alt+A work from anywhere, the list too (ADR 0098, S7b)", async () => {
  test.setTimeout(240_000)
  window = await startWindow()
  const { page } = window
  await draftTask(window)
  for (const text of ["call one", "call two", "call three"]) {
    await send(window, text)
  }
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")

  // In a terminal, s, z, u and the digits are typed: nothing is archived,
  // put off or shown.
  await openTerminal(page)
  await focusIs(page, "pane")
  await page.keyboard.type("echo s z u 1 2 3 4 /")
  await away(window, "archived", [])
  await away(window, "later", [])
  await expect(pickerOf(page)).toBeHidden()

  // Alt+A hides the sidebar and shows it again, the focus staying in the
  // terminal, where s still types.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await focusIs(page, "pane")
  await page.keyboard.type("s")
  await away(window, "archived", [])

  // / in the list opens the Banda menu, the one search (Roma,
  // 2026-11-12), whose field types the letters and the digits.
  await list.focus()
  await page.keyboard.press("/")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  await expect(search).toBeFocused()
  await page.keyboard.type("szu 12")
  await expect(search).toHaveValue("szu 12")
  // Esc clears the words, then shuts the menu.
  await page.keyboard.press("Escape")
  await expect(search).toHaveValue("")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  expect(await focusOf(page)).not.toBe("body")
  await away(window, "archived", [])

  // From the list, Alt+Z and Alt+S act on the Thread in focus, as they do
  // from anywhere, not on the pick.
  await cardOf(list, "call one").click()
  await focusIs(page, "pane")
  await list.focus()
  await page.keyboard.press("ArrowDown")
  await picked(page, list, "call two")
  await page.keyboard.press("Alt+Z")
  const picker = pickerOf(page)
  await expect(picker).toContainText("call one")
  await page.keyboard.press("Escape")
  await expect(picker).toBeHidden()
  expect(await focusOf(page)).not.toBe("body")
  await list.focus()
  await page.keyboard.press("Alt+S")
  await away(window, "archived", ["call one"])
  await expect(cardOf(list, "call one")).toHaveCount(0)
  await expect(cardOf(list, "call two")).toBeVisible()
  expect(await focusOf(page)).not.toBe("body")

  // Alt+U goes to what calls the Person: its Pane takes the focus, and the
  // pick follows it.
  await list.focus()
  await page.keyboard.press("Alt+U")
  await focusIs(page, "pane")
  await expect(list.locator("[aria-current=true]")).toHaveCount(1)
  const open = list.locator("[aria-current=true]")
  await expect(open).toHaveAttribute("aria-selected", "true")

  // Alt+A with the focus in the list hides it: the focus goes to the Pane
  // in focus, never to the page.
  await list.focus()
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()
  await focusIs(page, "pane")
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await focusIs(page, "pane")
})

/** The window at 1440×900, its desk's glass made of a picture. */
async function wide(window: Window) {
  wallpaper(window.dir)
  await sized(window, 1440)
}

/** The window in `mode`, on its glass, with no motion. */
async function look(window: Window, mode: "dark" | "light") {
  const { page, dir } = window
  const html = page.locator("html")
  writeFileSync(
    join(dir, "config/look.toml"),
    `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
  )
  if (mode === "dark") await expect(html).toHaveClass(/\bdark\b/)
  else await expect(html).not.toHaveClass(/\bdark\b/)
  await expect(html).toHaveAttribute("data-still", "")
  // The desk's picture paints a frame after the look comes.
  await page.waitForTimeout(250)
}

test("the pick's ring after a key, and none after a click, dark and light (ADR 0098, S7b)", async () => {
  test.setTimeout(240_000)
  window = await startWindow()
  const { page } = window
  await draftTask(window)
  await wide(window)
  for (const text of ["call one", "call two", "call three"]) {
    await send(window, text)
  }
  const waiting = Array.from({ length: 8 }, (_, at) => `wait ${at + 1}`)
  for (const text of waiting) await send(window, text)
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  const ring = (card: Locator) =>
    card.evaluate((one) => getComputedStyle(one).outlineStyle)
  await expect(list.locator("[data-card]")).toHaveCount(11)
  await leaveSidebar(page)

  for (const mode of ["dark", "light"] as const) {
    await look(window, mode)
    // By key: into the list, and by the arrows to the second card.
    await pickCard(page, list, "call two")
    await expect(list).toHaveAttribute("data-keyed", "")
    expect(await ring(cardOf(list, "call two"))).toBe("solid")
    await sidebar.screenshot({
      path: `test-results/sidebar-s7b-key-${mode}.png`,
    })

    // By a click on a section's head, which folds it: the list keeps the
    // focus and the pick, and there is no ring.
    const working = list.getByRole("option", { name: /^Working/ })
    await working.click()
    await expect(cardOf(list, "wait 1")).toHaveCount(0)
    await expect(list).toBeFocused()
    await expect(list).not.toHaveAttribute("data-keyed")
    expect(await ring(working)).toBe("none")
    await leaveSidebar(page)
    await sidebar.screenshot({
      path: `test-results/sidebar-s7b-click-${mode}.png`,
    })

    // A key brings the ring back, on the pick.
    await page.keyboard.press("ArrowUp")
    await picked(page, list, "call three")
    expect(await ring(cardOf(list, "call three"))).toBe("solid")
    await working.click()
    await expect(cardOf(list, "wait 1")).toBeVisible()
  }
})

/** The toast that says `words`. */
const toastOf = (page: Page, words: string | RegExp) =>
  toastsOf(page).getByRole("listitem").filter({ hasText: words })

/** Starts the Thread `text` from outside the Window, which asks its
 * Person at once. */
async function asking(window: Window, text: string) {
  call(window, "agents.send", { harness: "fake", text, settings: null })
  await expect(cardOf(sidebarOf(window.page), text)).toHaveAccessibleName(
    /, Asks, /
  )
}

/** The words of an asking card's refusal, and of a working one's: its
 * title, then its next line. */
const ASKS = /^“please ask first” asks you\.\s*Answer it, or Z puts it off\.$/
const WORKS =
  /^“wait for the build” is at work\.\s*Z puts it off until it's done\.$/

test("S S, and the toast's Undo, not Ctrl+Z, brings both cards back; S on a card that asks or works toasts why and the pick stays; the hint of its keys is read once (ADR 0098, S7c, decision 10 as amended)", async () => {
  test.setTimeout(240_000)
  window = await startWindow()
  const { page } = window
  await draftTask(window)
  await asking(window, "please ask first")
  await send(window, "wait for the build")
  for (const text of ["call one", "call two", "call three"]) {
    await send(window, text)
  }
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  // Into the list, described by the hint of its keys.
  await pickCard(page, list, "please ask first")
  await expect(list).toHaveAccessibleDescription(
    "S archives, Z puts off, U marks unread. Shift+F10 for more."
  )

  // S on the card that asks: its toast says why, the pick stays, nothing
  // is archived.
  await page.keyboard.press("s")
  await expect(toastOf(page, ASKS)).toBeVisible()
  await picked(page, list, "please ask first")
  await away(window, "archived", [])
  // And on the one at work.
  await pickCard(page, list, "wait for the build")
  await page.keyboard.press("s")
  await expect(toastOf(page, WORKS)).toBeVisible()
  await picked(page, list, "wait for the build")
  await away(window, "archived", [])

  // S S: two archived, the pick on the third.
  await pickCard(page, list, "call one")
  await page.keyboard.press("s")
  await picked(page, list, "call two")
  await page.keyboard.press("s")
  await picked(page, list, "call three")
  await away(window, "archived", ["call one", "call two"])
  const archived = toastOf(page, "Archived 2")
  await expect(archived).toBeVisible()

  // No key takes them back; the toast's Undo takes both.
  await page.keyboard.press("Control+z")
  await away(window, "archived", ["call one", "call two"])
  await archived.getByRole("button", { name: "Undo" }).click()
  await away(window, "archived", [])
  await expect(cardOf(list, "call one")).toBeVisible()
  await expect(cardOf(list, "call two")).toBeVisible()

  // The hint was read once: the list is described by it no more.
  await list.focus()
  await page.keyboard.press("Escape")
  await focusIs(page, "pane")
  await list.focus()
  await expect(list).toHaveAccessibleDescription("")
})

test("a refusal's toast, and the Archived toast with its Undo, dark and light (ADR 0098, S7c)", async () => {
  test.setTimeout(240_000)
  window = await startWindow()
  const { page } = window
  await draftTask(window)
  await wide(window)
  await asking(window, "please ask first")
  for (const text of ["call one", "call two", "call three"]) {
    await send(window, text)
  }
  const sidebar = sidebarOf(page)
  const list = sidebar.getByRole("listbox")
  await leaveSidebar(page)

  for (const mode of ["dark", "light"] as const) {
    await look(window, mode)
    await pickCard(page, list, "please ask first")
    await page.keyboard.press("s")
    const refusal = toastOf(page, ASKS)
    await expect(refusal).toBeVisible()
    await page.screenshot({
      path: `test-results/sidebar-s7c-refusal-${mode}.png`,
    })
    await expect(refusal).toBeHidden({ timeout: 15_000 })

    await page.keyboard.press("ArrowDown")
    await page.keyboard.press("s")
    await page.keyboard.press("s")
    await away(window, "archived", ["call one", "call two"])
    const archived = toastOf(page, "Archived 2")
    await expect(archived).toBeVisible()
    await page.screenshot({ path: `test-results/sidebar-s7c-undo-${mode}.png` })

    // Back as it was, for the other look.
    // The toast that asks for the Thread that asks stays: Notifications'.
    await archived.getByRole("button", { name: "Undo" }).click()
    await away(window, "archived", [])
    await expect(toastOf(page, /^Archived/)).toHaveCount(0)
    // Off the toasts, which hold while the pointer is on them.
    await leaveSidebar(page)
  }
})
