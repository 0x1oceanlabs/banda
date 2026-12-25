/**
 * Run in the desktop's window alone. Those that run at a door too are in
 * `thread-navigation.spec.ts` (`AT_THE_DOOR`, playwright.config.ts).
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  draftTask,
  leaveSidebar,
  lineOf,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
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
