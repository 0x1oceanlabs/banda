import { expect, type Locator, test } from "@playwright/test"
import { withoutHighlights } from "./older-browser"
import {
  agentSays,
  call,
  cardTask,
  editorCaret,
  draftTask,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("the Task card reveals actions on hover or focus and keeps each writer with their message", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  const card = page.locator("[data-next-card]")
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  const replies = card.locator("[data-slot=message][data-align=start]")
  const actions = replies.locator("[data-slot=message-meta] > div")
  // The scroller reserves room for a scrollbar on some platforms.
  // Its rows must still share both edges with the composer.
  const aligned = () =>
    card.evaluate((root) => {
      const [log, dock] = root.querySelectorAll("[data-chat]")
      const row = log
        .querySelector("[data-slot=message]")!
        .getBoundingClientRect()
      const frame = dock.getBoundingClientRect()
      const style = getComputedStyle(dock)
      return Math.max(
        Math.abs(row.left - frame.left - parseFloat(style.paddingLeft)),
        Math.abs(row.right - frame.right + parseFloat(style.paddingRight))
      )
    })
  await page.mouse.move(0, 0)
  await expect(actions).toHaveCSS("opacity", "0")
  const height = () => replies.evaluate((reply) => reply.clientHeight)
  const resting = await height()
  await replies.hover()
  await expect(actions).toHaveCSS("opacity", "1")
  expect(await height()).toBe(resting)
  await page.mouse.move(0, 0)
  await expect(actions).toHaveCSS("opacity", "0")

  await expect.poll(aligned).toBeLessThan(1)
  await box.fill("again")
  await box.press("Enter")
  await expect(replies.last()).toContainText("You said: again")
  await expect(actions).toHaveCount(2)
  await expect(actions.first()).toHaveCSS("opacity", "0")
  await expect(actions.last()).toHaveCSS("opacity", "0")
  // Two turns. The actions fill the space after the words. A summary
  // sits close to its reply, with more room before the next request.
  const gaps = () =>
    card.getByRole("log").evaluate((log) => {
      const rects = Array.from(
        log.querySelectorAll(
          "[data-slot=bubble-content], [data-slot=message-meta], [data-slot=trace-line], [data-quotable]"
        ),
        (el) => el.getBoundingClientRect()
      )
      return rects.slice(1).map((rect, i) => rect.top - rects[i].bottom)
    })
  // Bubble → actions → reply → actions. The reply's actions stand 4 px
  // down, their middle on the middle of the fold beside them, so 20 of
  // the 24 px are left under them.
  // The actions' row counts in the 24 px between turns (#5716). The
  // touch buttons are taller, so measure from the edges of the actions
  // themselves.
  const turn = [0, 0, 4]
  const expected = [...turn, 20, ...turn]
  await expect.poll(gaps).toEqual(expected)
  const copy = actions.first().getByRole("button", { name: "Copy the message" })
  await copy.focus()
  await expect(actions.first()).toHaveCSS("opacity", "1")
  await expect(actions.first().locator("time")).toHaveCSS("opacity", "1")
  expect(await gaps()).toEqual(expected)
  // The button hangs over the text edge. Its outer edge stays clickable.
  await copy.hover({ position: { x: 2, y: 12 } })
  await page.mouse.move(0, 0)
  await box.focus()
  await expect(actions.first()).toHaveCSS("opacity", "0")
  await replies.first().hover()
  await expect(actions.first()).toHaveCSS("opacity", "1")
  await page.setViewportSize({ width: 360, height: 800 })
  await expect.poll(gaps).toEqual(expected)
  await page.setViewportSize({ width: 1440, height: 815 })

  await agentSays(window, "send", { harness: "fake", text: "look around" })
  const other = card.locator("[data-slot=bubble-content]").filter({
    has: page.getByRole("button", { name: "Answered by look around" }),
  })
  const preview = other.getByRole("button", { name: /^You said:/ })
  await expect(preview).toHaveAttribute("aria-expanded", "false")
  await expect(other.locator("[data-quotable]")).toBeHidden()
  await preview.press("Enter")
  await expect(other.locator("[data-quotable]")).toContainText("look around")
  await other.getByRole("button", { name: "Collapse message" }).click()
  await expect(preview).toHaveAttribute("aria-expanded", "false")
  await page.setViewportSize({ width: 360, height: 800 })
  await box.fill("toil 5 " + "long message ".repeat(50))
  await box.press("Enter")
  const work = card
    .getByRole("button", { name: /Worked for .*edited a file/ })
    .last()
  await expect(work).toBeVisible()
  const expand = card.getByRole("button", { name: "Show more" })
  await expand.click()
  await card.getByRole("button", { name: "Show less" }).click()
  await expect(expand).toBeVisible()
  // One line beside the reply's actions, cut at its end, its arrow kept
  // (#5716): what it opens to says it whole.
  const title = work.locator("[data-quiet-words]")
  await expect
    .poll(() =>
      title.evaluate(
        (el) =>
          el.scrollWidth > el.clientWidth &&
          el.clientHeight <= parseFloat(getComputedStyle(el).lineHeight) + 1
      )
    )
    .toBe(true)
  await expect(work.locator("svg")).toBeInViewport({ ratio: 1 })
  await expect
    .poll(() =>
      card.getByRole("log").evaluate((el) => el.scrollWidth <= el.clientWidth)
    )
    .toBe(true)
  await expect.poll(aligned).toBeLessThan(1)
  await work.click()
  await expect(work).toHaveAttribute("aria-expanded", "true")
})

test("the clock shares one row with a running command and its history opens", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  const command =
    "unzip -l /home/demo/example/project/folder/attachments/01234567-89ab-cdef/files/review.zip"
  await composer.fill("doing execute " + command)
  await composer.press("Enter")
  await page.setViewportSize({ width: 390, height: 800 })
  const card = page.locator("[data-next-card]")
  const call = card.getByText(/^Running unzip/)
  const clock = card.getByText(/^· \d+.*s$/)
  await expect(card.getByText(/^Working for/)).toHaveCount(0)
  await expect(clock).toBeVisible()
  await expect(call).toHaveCount(1)
  // The shimmer and the overflow fade compete for the same CSS animation.
  await expect
    .poll(() =>
      call.evaluate(
        (el) =>
          el.scrollWidth > el.clientWidth &&
          parseFloat(getComputedStyle(el).getPropertyValue("--scroll-fade-e")) >
            0
      )
    )
    .toBe(true)
  const step = (await call.boundingBox())!
  const time = (await clock.boundingBox())!
  expect(time.y).toBe(step.y)
  expect(time.x).toBeGreaterThanOrEqual(step.x + step.width)
  const history = card.getByRole("button", { name: /Running unzip/ }).first()
  await history.press("Enter")
  await expect(history).toHaveAttribute("aria-expanded", "true")
  await expect(call).toHaveCount(1)
  const full = card.getByText("$ " + command, { exact: true })
  await expect(full).toBeVisible()
  await history.press("Enter")
  await expect(full).toBeHidden()
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("answered README.md")
  await box.press("Enter")
  // The turn's one line opens to its steps so far (#5716).
  await card.getByRole("button", { name: /^Working for/ }).click()
  await card.getByRole("button", { name: "Ran unzip -l …/review.zip" }).click()
  await expect(full).toBeVisible()
  await expect(card.getByRole("button", { name: "Copy command" })).toBeVisible()
})

test("the Task card previews an exchange and Find opens both sides without losing a manual expansion", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill("poster")
  await composer.press("Enter")
  await expect(page.getByText("You said: poster")).toBeVisible()
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(page.getByText("Waiting.")).toBeVisible()
  await page.setViewportSize({ width: 390, height: 900 })
  const card = page.locator("[data-next-card]")
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  const request = "Check the poster"
  const detail = "Inspect the baseline of the festival title."
  await agentSays(window, "send", {
    harness: "fake",
    text: `${request}\n\n${detail}`,
  })
  // What it asked another Task is one grey line, which says how it
  // stands and opens to the letter and to its Task (#5716).
  const sent = card.getByRole("group", { name: /^Asked / })
  const preview = sent.getByRole("button", { name: /^Asked / })
  await expect(preview).toContainText(/ · answered$/)
  await expect(preview).toHaveAttribute("aria-expanded", "false")
  const body = sent.locator("[data-slot=trace-collapsible-content]")
  await expect(body).toBeHidden()
  await box.fill("finish")
  await box.press("Enter")
  const incoming = card.locator("[data-slot=bubble-content]").filter({
    has: page.getByRole("button", { name: /Answered by/ }),
  })
  const answer = incoming.getByRole("button", { name: /^You said:/ })
  await expect(answer).toHaveAttribute("aria-expanded", "false")
  // Find opens the line on what it holds, and shuts it as it goes.
  await box.press("ControlOrMeta+f")
  const find = card.getByRole("textbox", { name: "Find in thread" })
  await find.fill("baseline")
  await expect(body).toContainText(detail)
  await find.press("Escape")
  // Its turn ended, so the line is in the turn's fold, shut with Find.
  await expect(preview).toBeHidden()
  await card.getByRole("button", { name: /^Worked for \d+s$/ }).click()
  await expect(preview).toHaveAttribute("aria-expanded", "false")
  await preview.click()
  await expect(body).toContainText(detail)
  // The Task takes its title from the request. A long title must not
  // push its button out of the column.
  const destination = sent.getByRole("button", { name: /^Open / })
  await expect(destination).toBeVisible()
  const link = (await destination.boundingBox())!
  const column = (await card.getByRole("log").boundingBox())!
  expect(link.x + link.width).toBeLessThanOrEqual(column.x + column.width)
  await box.press("ControlOrMeta+f")
  await find.fill("baseline")
  await expect(incoming.locator("[data-quotable]")).toContainText(detail)
  await find.press("Escape")
  await expect(answer).toHaveAttribute("aria-expanded", "false")
  // Opened by hand, it stays open after a find.
  await expect(preview).toHaveAttribute("aria-expanded", "true")
  await preview.click()
  await expect(preview).toHaveAttribute("aria-expanded", "false")
  await answer.click()
  const shown = incoming.locator("[data-quotable]")
  await expect(shown).toContainText(detail)
  await expect(shown).toBeInViewport({ ratio: 0.99 })
  expect(
    await card
      .getByRole("log")
      .evaluate((el) => el.scrollWidth <= el.clientWidth)
  ).toBe(true)
})

async function findInTask(text: string) {
  window = await startWindow()
  const { card, composer } = await cardTask(window, "amber417")
  await expect(card.getByText("You said: amber417")).toBeVisible()
  await window.page.setViewportSize({ width: 728, height: 640 })
  call(window, "agents.send", {
    thread: threadNamed(window, "amber417")!.id,
    text,
    settings: null,
  })
  const find = card.getByRole("textbox", { name: "Find in thread" })
  return { card, composer, find }
}

/** A message folded in the Thread, whose last line, `end`, is out of
 * sight. */
async function findInFolded() {
  const end = "Final check amber417"
  const { card, composer, find } = await findInTask(
    [
      "wait",
      ...Array.from({ length: 22 }, (_, i) => `Section ${i + 1}`),
      end,
    ].join("\n")
  )
  const tail = card.getByText(end, { exact: true })
  await expect(card.getByText("Waiting.")).toBeVisible()
  await expect(tail).not.toBeInViewport()
  return { card, composer, find, end, tail }
}

test("Find shows the current hit in a folded message and respects a manual expansion (#4502)", async () => {
  const { card, composer, find, end, tail } = await findInFolded()
  const more = card.getByRole("button", { name: "Show more" })
  await expect(more).toBeVisible()
  await composer.press("ControlOrMeta+f")
  await find.fill("amber417")
  await expect(card.getByText("1 of 3")).toBeVisible()
  await expect
    .poll(() =>
      find.evaluate((field) => {
        const hit = CSS.highlights.get("find-current")?.values().next().value
        const bar = field.closest("[data-find-skip]")!.getBoundingClientRect()
        return (
          hit instanceof Range && hit.getBoundingClientRect().top >= bar.bottom
        )
      })
    )
    .toBe(true)
  await expect(more).toBeVisible()
  await find.press("Shift+Enter")
  await expect(card.getByText("3 of 3")).toBeVisible()
  await expect(tail).toBeInViewport({ ratio: 0.99 })
  await find.press("Enter")
  await expect(more).toBeVisible()
  await find.fill(end)
  await expect(tail).toBeInViewport({ ratio: 0.99 })
  await find.fill("")
  await expect(more).toBeVisible()
  await find.fill(end)
  await expect(tail).toBeInViewport({ ratio: 0.99 })
  await find.press("Escape")
  await expect(more).toBeVisible()
  await more.click()
  await composer.press("ControlOrMeta+f")
  await find.fill(end)
  await expect(tail).toBeInViewport({ ratio: 0.99 })
  await find.press("Escape")
  await expect(card.getByRole("button", { name: "Show less" })).toBeVisible()
})

test("Find scrolls to each hit in a browser with no highlights, as Safari before 17.2 (#5544)", async () => {
  const { card, composer, find, tail } = await findInFolded()
  await withoutHighlights(window.page)
  await composer.press("ControlOrMeta+f")
  await find.fill("amber417")
  await expect(card.getByText("1 of 3")).toBeVisible()
  await find.press("Shift+Enter")
  await expect(card.getByText("3 of 3")).toBeVisible()
  await expect(tail).toBeInViewport({ ratio: 0.99 })
  await find.press("Escape")
  await expect(find).toBeHidden()
  await expect(composer).toBeFocused()
})

test("Find in one Thread keeps its marks while another beside it is written to, finds words and closes (#4063)", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window, "amber one")
  await expect(card.getByText("You said: amber one")).toBeVisible()
  // The words marked in one Thread, and the one found now.
  const marks = (thread: Locator) =>
    thread.evaluate((root) =>
      ["find", "find-current"].map(
        (name) =>
          Array.from(CSS.highlights.get(name) ?? []).filter(
            (hit) => hit instanceof Range && root.contains(hit.startContainer)
          ).length
      )
    )
  await composer.press("ControlOrMeta+f")
  await card.getByRole("textbox", { name: "Find in thread" }).fill("amber")
  await expect.poll(() => marks(card)).toEqual([2, 1])

  // The Drawer's Thread, whose Find is closed, says something.
  await page.keyboard.press("Alt+Backquote")
  const drawer = page.getByRole("dialog", { name: "Drawer" })
  const other = drawer.getByRole("textbox", { name: "Message to Fake AI" })
  await other.fill("amber two")
  await other.press("Enter")
  await expect(drawer.getByText("You said: amber two")).toBeVisible()
  expect(await marks(card)).toEqual([2, 1])

  // It finds words of its own, then closes its Find.
  await other.press("ControlOrMeta+f")
  const find = drawer.getByRole("textbox", { name: "Find in thread" })
  await find.fill("two")
  await expect.poll(() => marks(drawer)).toEqual([2, 1])
  expect(await marks(card)).toEqual([2, 1])
  await find.press("Escape")
  await expect.poll(() => marks(drawer)).toEqual([0, 0])
  expect(await marks(card)).toEqual([2, 1])
})

test("Find marks a phrase across inline styles but keeps paragraphs apart (#4502)", async () => {
  const { card, composer, find } = await findInTask(
    "Сверь **план** релиза и `build.42` сейчас.\n\nИ buildX42 сейчас.\n\nLast part\n\nFirst part"
  )
  await expect(card.getByText(/You said: Сверь/)).toBeVisible()
  await composer.pressSequentially("A.")
  await composer.press("ArrowLeft")
  // Find opens once the editor has the caret: Escape gives back the
  // editor's, not the page's.
  await expect.poll(() => editorCaret(composer)).toBe(1)
  await composer.press("ControlOrMeta+f")
  const marks = () =>
    card.evaluate(() => Array.from(CSS.highlights.get("find") ?? [], String))
  await find.fill("ПЛАН релиза")
  await expect.poll(marks).toEqual(["план релиза", "план релиза"])
  await find.fill("и build.42 сей")
  await expect.poll(marks).toEqual(["и build.42 сей", "и build.42 сей"])
  await find.fill("partFirst")
  await expect(card.getByText("No results")).toBeVisible()
  // The next key can arrive before the browser restores the caret.
  const returned = await find.evaluate((field) => {
    field.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true })
    )
    return document.getSelection()?.anchorOffset
  })
  expect(returned).toBe(1)
  await window.page.keyboard.type(" draft")
  await expect(composer).toHaveText("A draft.")
})

test("the Task card keeps the whole reply selectable and Quote in the Pane as it narrows", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill(
    "Quote these words. " + "Another line of prose. ".repeat(9)
  )
  await composer.press("Enter")
  await expect(page.locator("[data-quotable]")).toContainText(
    "Quote these words."
  )
  await page.setViewportSize({ width: 1440, height: 815 })
  const card = page.locator("[data-next-card]")
  const reply = card.locator("[data-quotable]")
  const quote = card.getByRole("button", { name: "Quote", exact: true })
  await expect(reply).toBeVisible()
  // The row's paint containment used to round off the first letter.
  await expect
    .poll(() =>
      reply.evaluate((el) => {
        const { left, top } = el.getBoundingClientRect()
        return el.contains(document.elementFromPoint(left + 1, top + 1))
      })
    )
    .toBe(true)
  await reply
    .locator("p")
    .first()
    .evaluate((el) => document.getSelection()!.selectAllChildren(el))
  // Paint behind the transparent border too, even over another line.
  await expect(quote).toHaveCSS("background-clip", "border-box")
  await quote.hover()
  await expect(quote).toHaveCSS("background-clip", "border-box")
  await page.setViewportSize({ width: 390, height: 815 })
  await expect(quote).toBeInViewport({ ratio: 1 })
  await quote.click()
  await expect(card.locator("blockquote")).toContainText("Quote these words.")
})

test("Quote sits beside a finished line and follows the moving end below a partial line", async () => {
  window = await startWindow()
  const { page } = window
  const { composer } = await draftTask(window)
  await composer.fill(
    "A short **ending**.\n\n**The next paragraph stays readable beside the selection.**"
  )
  await composer.press("Enter")
  await expect(page.locator("[data-quotable]")).toContainText("A short ending.")
  await page.setViewportSize({ width: 1440, height: 815 })
  const card = page.locator("[data-next-card]")
  const reply = card.locator("[data-quotable]")
  const quote = card.getByRole("button", { name: "Quote", exact: true })
  const first = reply.locator("p").first()
  await first.evaluate((el) => document.getSelection()!.selectAllChildren(el))
  await expect(quote).toBeVisible()
  const last = await first.evaluate(() => {
    const rects = document.getSelection()!.getRangeAt(0).getClientRects()
    const end = rects[rects.length - 1]!
    return { right: end.right, bottom: end.bottom }
  })
  const pill = (await quote.boundingBox())!
  expect(pill.x).toBeGreaterThan(last.right)
  expect(pill.y).toBeLessThan(last.bottom)
  const next = (await reply.locator("p").nth(1).boundingBox())!
  expect(pill.y + pill.height).toBeLessThan(next.y)

  // With more words on the line, stay just below the released end.
  const partial = await first.evaluate((el) => {
    const node = el.firstChild!
    const selection = document.getSelection()!
    selection.setBaseAndExtent(node, 0, node, node.textContent!.length)
    const { left, right, bottom } = selection
      .getRangeAt(0)
      .getBoundingClientRect()
    return { left, right, bottom }
  })
  await expect
    .poll(async () => (await quote.boundingBox())!.y)
    .toBeGreaterThan(partial.bottom)
  const forward = (await quote.boundingBox())!
  expect(forward.x).toBeGreaterThan(partial.right)
  expect(forward.x - partial.right).toBeLessThan(forward.height)
  expect(forward.y - partial.bottom).toBeLessThan(forward.height)

  // Reverse the same selection. The release point is now the left edge.
  await first.evaluate((el) => {
    const node = el.firstChild!
    document
      .getSelection()!
      .setBaseAndExtent(node, node.textContent!.length, node, 0)
  })
  await expect
    .poll(async () => (await quote.boundingBox())!.x)
    .toBeCloseTo(partial.left, 0)
  expect((await quote.boundingBox())!.y).toBeGreaterThan(partial.bottom)
  await card.getByRole("button", { name: /^Worked for/ }).click({ trial: true })
  await quote.click()
  await expect(card.locator("blockquote")).toHaveText("You said: A short")
})
