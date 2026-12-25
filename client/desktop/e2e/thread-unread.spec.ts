import { expect, type Page, test } from "@playwright/test"
import {
  addWork,
  call,
  draftTask,
  leaveSidebar,
  lineOf,
  placeOf,
  projectId,
  startWindow,
  type Window,
  toastsOf,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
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
