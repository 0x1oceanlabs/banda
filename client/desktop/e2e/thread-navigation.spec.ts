import { expect, test } from "@playwright/test"
import { cardTask, lineOf, startWindow, type Window } from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("sizing a Task's words holds the line being read, Quote and both ends of the chat", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window)
  await expect(card.getByText("You said: hello")).toBeVisible()
  const paragraphs = (
    "A paragraph to read before going on. ".repeat(4) + "\n\n"
  ).repeat(12)
  const mark = "Keep this line in sight."
  await composer.fill(paragraphs + mark + "\n\n" + paragraphs)
  await composer.press("Enter")
  const view = card.locator("[data-slot=message-scroller-viewport]")
  const line = view.locator("[data-quotable]").getByText(mark, { exact: true })
  const end = card.locator("[data-slot=message-scroller-button]")
  await expect(line).toBeVisible()
  await expect(end).toHaveAttribute("data-active", "false")
  const distance = () =>
    line.evaluate((el) => {
      const box = el.getBoundingClientRect()
      const view = el.closest("[data-slot=message-scroller-viewport]")!
      const frame = view.getBoundingClientRect()
      return Math.abs(box.top + box.height / 2 - frame.top - frame.height / 2)
    })
  await view.hover()
  await page.mouse.wheel(0, -Math.round(await distance()))
  await expect.poll(distance).toBeLessThan(2)
  await expect(end).toHaveAttribute("data-active", "true")
  const badge = page.getByRole("status", { name: "Zoom" })
  await page.keyboard.press("Control+Equal")
  await page.keyboard.press("Control+Equal")
  await expect(badge).toHaveText("125%")
  await expect.poll(distance).toBeLessThan(2)
  await page.keyboard.press("Control+Digit0")
  await expect(badge).toHaveText("100%")
  await expect.poll(distance).toBeLessThan(2)

  // Once a line is selected, keep that line by Quote, off centre.
  await page.mouse.wheel(0, (await view.boundingBox())!.height / 4)
  await expect.poll(distance).toBeGreaterThan(100)
  await line.evaluate((el) => document.getSelection()!.selectAllChildren(el))
  const quote = card.getByRole("button", { name: "Quote", exact: true })
  await expect(quote).toBeVisible()
  const selected = () =>
    page.evaluate(
      () =>
        document.getSelection()!.getRangeAt(0).getBoundingClientRect().bottom
    )
  const bottom = await selected()
  await page.keyboard.press("Control+Equal")
  await page.keyboard.press("Control+Equal")
  await expect(badge).toHaveText("125%")
  await expect(quote).toBeInViewport()
  expect(Math.abs((await selected()) - bottom)).toBeLessThan(2)

  // Reset the size on the way down. The arrow disappears as soon as
  // the trip starts, before the viewport has reached the last line.
  await end.click()
  await expect(end).toHaveAttribute("data-active", "false")
  await page.keyboard.press("Control+Digit0")
  await expect(badge).toHaveText("100%")
  await expect
    .poll(() =>
      view.evaluate((el) => el.scrollHeight - el.clientHeight - el.scrollTop)
    )
    .toBeLessThan(2)
  await expect(end).toHaveAttribute("data-active", "false")

  await view.hover()
  await page.mouse.wheel(0, -(await view.evaluate((el) => el.scrollHeight)))
  const top = () => view.evaluate((el) => el.scrollTop)
  await expect.poll(top).toBe(0)
  await page.keyboard.press("Control+Equal")
  await expect(badge).toHaveText("110%")
  expect(await top()).toBe(0)

  // The chosen size belongs to this Task, including on the way back.
  const other = await cardTask(window, "Another Task")
  const reply = other.card.getByText("You said: Another Task")
  expect(await reply.evaluate((el) => el.currentCSSZoom)).toBe(1)
  await lineOf(page, "hello").click()
  expect(await line.evaluate((el) => el.currentCSSZoom)).toBeCloseTo(1.1)
})

test("sizing the words keeps Find's visible match even at the end", async () => {
  window = await startWindow()
  const { page } = window
  await page.setViewportSize({ width: 1280, height: 800 })
  const { card, composer } = await cardTask(window)
  await expect(card.getByText("You said: hello")).toBeVisible()
  await composer.fill("A line to find.\n\n" + "One more line.\n\n".repeat(12))
  await composer.press("Enter")
  const words = "You said: A line to find."
  const match = card.getByText(words, { exact: true })
  await expect(match).toBeInViewport()
  await composer.press("ControlOrMeta+f")
  const find = card.getByRole("textbox", { name: "Find in thread" })
  await find.fill(words)
  await expect(card.getByText("1 of 1")).toBeVisible()
  const end = card.locator("[data-slot=message-scroller-button]")
  await expect(end).toHaveAttribute("data-active", "false")
  const position = () =>
    match.evaluate((el) => {
      const range = document.createRange()
      range.selectNodeContents(el)
      return range.getBoundingClientRect().bottom
    })
  const before = await position()
  await find.press("Control+Equal")
  await find.press("Control+Equal")
  await expect(page.getByRole("status", { name: "Zoom" })).toHaveText("125%")
  await expect(end).toHaveAttribute("data-active", "true")
  await expect(match).toBeInViewport({ ratio: 1 })
  expect(Math.abs((await position()) - before)).toBeLessThan(2)
})

test("the chat and composer centre in the space left by Details", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  const details = card.getByRole("complementary", { name: "Details" })
  const view = card.locator("[data-slot=message-scroller-viewport]")
  const message = view.locator("[data-slot=message-scroller-item]").first()
  const dock = card.locator("[data-dock=tile]")
  const centred = async (beside: boolean) => {
    const pane = (await view.boundingBox())!
    const right = beside
      ? (await details.boundingBox())!.x
      : pane.x + pane.width
    const middle = (pane.x + right) / 2
    for (const part of [message, dock]) {
      const box = (await part.boundingBox())!
      expect(Math.abs(box.x + box.width / 2 - middle)).toBeLessThan(1)
    }
  }
  for (const width of [1430, 1900]) {
    await page.setViewportSize({ width, height: 815 })
    await expect(details).toBeVisible()
    await expect(() => centred(true)).toPass()
  }
  const toggle = card.getByRole("button", { name: "Details" })
  const width = (await dock.boundingBox())!.width
  await toggle.click()
  await expect(details).toBeHidden()
  await expect(() => centred(false)).toPass()
  expect((await dock.boundingBox())!.width).toBe(width)
  await toggle.click()
  await expect(details).toBeVisible()
  await expect(() => centred(true)).toPass()
  await page.setViewportSize({ width: 728, height: 815 })
  await expect(details).toBeHidden()
  await expect(() => centred(false)).toPass()
})

test("the Task card centres the end button on the chat, keeps the message marks in sight where it is wide, folds them to a handle where it is narrow, and fades the scrollbar", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window)
  for (const word of ["earliest", "middle", "latest"]) {
    await composer.fill(word + "\n\n" + "A line of text.\n\n".repeat(15))
    await composer.press("Enter")
    await expect(
      card.locator("[data-quotable]").filter({ hasText: word })
    ).toHaveCount(1)
  }
  await page.setViewportSize({ width: 1430, height: 815 })
  const view = card.locator("[data-slot=message-scroller-viewport]")
  const end = card.locator("[data-slot=message-scroller-button]")
  const rail = card.getByRole("navigation", { name: "Your messages" })
  const marks = rail.locator("[data-slot=marks]")
  const handle = rail.locator("[data-slot=marks-handle]")
  const bar = card.locator(
    "[data-slot=message-scroller] [data-slot=scroll-area-scrollbar]"
  )
  await expect(
    card.getByRole("complementary", { name: "Details" })
  ).toBeVisible()
  // The marks are there before the pointer finds them, and stay.
  await expect(rail.getByRole("button")).toHaveCount(4)
  await expect(rail).toBeInViewport({ ratio: 1 })
  await expect(marks).toHaveCSS("opacity", "1")
  await expect(handle).toBeHidden()
  await view.hover()
  await page.mouse.wheel(0, -450)
  await expect(bar).toHaveCSS("opacity", "1")
  await expect(handle).toBeHidden()
  await expect(end).toHaveAttribute("data-active", "true")
  await expect(end).toHaveCSS("background-clip", "border-box")
  const centre = async () => {
    const button = (await end.boundingBox())!
    const dock = (await card.locator("[data-chat]").last().boundingBox())!
    return Math.abs(button.x + button.width / 2 - dock.x - dock.width / 2)
  }
  await expect.poll(centre).toBeLessThan(1)
  await expect(bar).toHaveCSS("opacity", "0")
  const thumb = bar.locator("[data-slot=scroll-area-thumb]")
  await thumb.hover()
  await expect(bar).toHaveCSS("opacity", "1")
  const grip = (await thumb.boundingBox())!
  const before = await view.evaluate((el) => el.scrollTop)
  await page.mouse.down()
  await page.mouse.move(grip.x + grip.width / 2, grip.y - 20, { steps: 4 })
  await page.mouse.up()
  await page.mouse.move(0, 0)
  await expect(bar).toHaveCSS("opacity", "0")
  expect(await view.evaluate((el) => el.scrollTop)).toBeLessThan(before)
  const first = rail.getByRole("button", { name: /^earliest/ })
  expect((await rail.boundingBox())!.x).toBe((await view.boundingBox())!.x)
  await first.hover()
  await expect(bar).toHaveCSS("opacity", "0")
  await first.click()
  await page.mouse.move(0, 0)
  await expect(marks).toHaveCSS("opacity", "1")
  await expect(
    view.locator("[data-scroll-anchor=true]").filter({ hasText: "earliest" })
  ).toBeInViewport()
  await page.setViewportSize({ width: 390, height: 800 })
  await expect.poll(centre).toBeLessThan(1)
  // Narrow, the marks fold away: a handle shows while the Person
  // scrolls, as the scrollbar does, and the edge unfolds the marks.
  await expect(marks).toHaveCSS("opacity", "0")
  await expect(handle).toHaveCSS("opacity", "0")
  await view.hover()
  // The handle is whole only between its fade in and half a second
  // after the last scroll: keep scrolling until it is seen so.
  await expect(async () => {
    await page.mouse.wheel(0, 40)
    await expect(handle).toHaveCSS("opacity", "1", { timeout: 400 })
  }).toPass()
  await expect(marks).toHaveCSS("opacity", "0")
  await expect(handle).toHaveCSS("opacity", "0")
  await rail.hover()
  await expect(marks).toHaveCSS("opacity", "1")
  await expect(handle).toBeHidden()
  await view.hover()
  await expect(marks).toHaveCSS("opacity", "0")
  await first.focus()
  await expect(marks).toHaveCSS("opacity", "1")
  await end.click()
  await expect(end).toHaveAttribute("data-active", "false")
})

test("a turn's end moves nothing over its last words: its work is one line under them while it runs, its fold after, and the reply stands where it stood, in a short talk and in one that scrolls (#5716)", async () => {
  window = await startWindow()
  const { card, composer } = await cardTask(window, "hello")
  const view = card.locator("[data-slot=message-scroller-viewport]")
  // Where the last reply's row stands on the screen, each frame from its
  // first words on, and the line under it: the turn's, then its fold.
  const watch = () =>
    view.evaluate((el) => {
      const seen: { top: number; under: string }[] = []
      const frame = () => {
        const rows = [...el.querySelectorAll("[data-chat=talk] > *")]
        const reply = rows.findLast(
          (row) => row.querySelector("h1, h2, h3")?.textContent === "Done"
        )
        if (reply && reply !== (window as { was?: Element }).was)
          seen.push({
            top: reply.getBoundingClientRect().top,
            under: (reply.nextElementSibling?.textContent ?? "").slice(0, 7),
          })
        if (seen.at(-1)?.under !== "stop") requestAnimationFrame(frame)
      }
      ;(window as { seen?: typeof seen }).seen = seen
      ;(window as { was?: Element }).was = [
        ...el.querySelectorAll("[data-chat=talk] > *"),
      ].findLast(
        (row) => row.querySelector("h1, h2, h3")?.textContent === "Done"
      )
      requestAnimationFrame(frame)
    })
  const watched = () =>
    view.evaluate(() => {
      const { seen } = window as unknown as {
        seen: { top: number; under: string }[]
      }
      seen.push({ top: 0, under: "stop" })
      return seen.slice(0, -1)
    })
  const folds = view.getByRole("button", { name: /^Worked for / })
  const before = await folds.count()
  // The first turn's talk fits the view; by the third it scrolls.
  for (const turn of [1, 2, 3]) {
    await watch()
    await composer.fill("toil 4 paced")
    await composer.press("Enter")
    await expect(view.getByText("The work of 4 calls is done.")).toHaveCount(
      turn
    )
    await expect(
      card.getByRole("button", { name: "Send", exact: true })
    ).toBeVisible()
    await expect(folds).toHaveCount(before + turn)
    // The frames after the end, the scroller's own settling among them.
    await view.evaluate(
      () =>
        new Promise((done) =>
          requestAnimationFrame(() => requestAnimationFrame(done))
        )
    )
    const seen = await watched()
    // Under it the turn's one line, with its clock or its step, then its
    // fold.
    const ended = seen.filter(({ under }) => under === "Worked ")
    expect(ended.length, `turn ${turn}`).toBeGreaterThan(0)
    expect(seen.length - ended.length, `turn ${turn}`).toBeGreaterThan(0)
    // Just before the end and in each frame after it. The scroller sets
    // its room anew at the end, by up to 2 px.
    const stood = seen.findLast(({ under }) => under !== "Worked ")!.top
    for (const { top } of ended)
      expect(
        Math.abs(top - stood),
        `turn ${turn}: ${JSON.stringify(seen.slice(-6))}`
      ).toBeLessThanOrEqual(2)
  }
  expect(await view.evaluate((el) => el.scrollTop)).toBeGreaterThan(0)
})

test("finishing work keeps the reader's place and a draft belongs to its Task", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window, "toil 5")
  const view = card.locator("[data-slot=message-scroller-viewport]")
  const history = view.getByRole("button", { name: /^Worked for/ }).first()
  await expect(history).toBeVisible()
  await page.setViewportSize({ width: 1440, height: 540 })
  await composer.fill("toil 32 paced")
  await composer.press("Enter")
  await expect(view.getByText(/^Call 7 is done/)).toBeVisible()
  await view.hover()
  // Up to the first turn's fold, which stands under its reply (#5716).
  const middle = await view.evaluate((el) => {
    const { top, height } = el.getBoundingClientRect()
    return top + height / 2
  })
  await page.mouse.wheel(0, (await history.boundingBox())!.y - middle)
  await expect(history).toBeInViewport({ ratio: 1 })
  await history.press("Enter")
  await expect(history).toHaveAttribute("aria-expanded", "true")
  const end = card.getByRole("button", { name: "Scroll to end" })
  await expect(end).toHaveAttribute("data-active", "true")
  await expect(
    card.getByRole("button", { name: "Stop", exact: true })
  ).toBeVisible()
  // Opened, it comes into view: where it stands once that is over.
  let top = Number.NaN
  await expect(async () => {
    const was = top
    top = (await history.boundingBox())!.y
    expect(top).toBe(was)
  }).toPass()

  // Let the turn finish without touching the keyboard or the scroller.
  await expect(view.getByText("The work of 32 calls is done.")).toBeVisible()
  await expect(
    card.getByRole("button", { name: "Send", exact: true })
  ).toBeVisible()
  await expect(history).toBeFocused()
  await expect(history).toHaveAttribute("aria-expanded", "true")
  expect(Math.abs((await history.boundingBox())!.y - top)).toBeLessThan(1)
  await end.click()
  await expect
    .poll(() =>
      view.evaluate((el) => el.scrollHeight - el.clientHeight - el.scrollTop)
    )
    .toBeLessThan(1)

  await composer.fill("Check the last change")
  const other = await cardTask(window, "A different Task")
  await expect(other.composer).toHaveText("")
  await lineOf(page, "toil 5").click()
  await expect(composer).toHaveText("Check the last change")
})
