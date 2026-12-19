import { expect, type Locator, test } from "@playwright/test"
import {
  agentSays,
  cardTask,
  firstThread,
  pictures,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** The zoom it is drawn at, its own and its parents'. */
const zoomOf = (element: Locator) => element.evaluate((el) => el.currentCSSZoom)

test("Ctrl with + − 0 sizes a Thread's words, not its controls", async () => {
  window = await startWindow({ old: true })
  const { page } = window
  const { thread, composer } = await firstThread(page)
  const badge = page.getByRole("status", { name: "Zoom" })
  // Before the Thread is made: it keeps the size once it is.
  await composer.press("Control+Equal")
  await expect(badge).toHaveText("110%")
  await composer.fill("A reply with `code` in it.")
  await composer.press("Enter")
  const reply = thread.locator("[data-quotable]")
  await expect(reply).toContainText("A reply with")
  expect(await zoomOf(reply)).toBeCloseTo(1.1)
  expect(
    await zoomOf(thread.locator("[data-slot=bubble-content]"))
  ).toBeCloseTo(1.1)
  expect(await zoomOf(composer)).toBe(1)
  await page.screenshot({ path: "test-results/thread-size.png" })
  // It goes after a moment.
  await expect(badge).toBeHidden()

  await composer.press("Control+Minus")
  await composer.press("Control+Minus")
  await expect(badge).toHaveText("90%")
  expect(await zoomOf(reply)).toBeCloseTo(0.9)
  await composer.press("Control+Digit0")
  await expect(badge).toHaveText("100%")
  expect(await zoomOf(reply)).toBe(1)
})

test("the Task card fits a long request, a rich reply and another Agent at both text sizes", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window, "Проверь макет")
  const log = card.getByRole("log")
  const widths = [1440, 728, 390, 360]
  const fits = () =>
    log.evaluate((el) =>
      [el, ...el.querySelectorAll("[data-slot=bubble-content]")].every(
        (box) => box.scrollWidth <= box.clientWidth
      )
    )
  const checkAndCapture = async (name: string) => {
    for (const width of widths) {
      await page.setViewportSize({ width, height: 900 })
      await expect.poll(fits, { message: `${name} at ${width}px` }).toBe(true)
    }
    await pictures(window, name, widths)
  }
  await expect(log.getByText("You said: Проверь макет")).toBeVisible()
  // Keep the other Task's completion notice off the pictures.
  await page.keyboard.press("Alt+KeyQ")
  await page.mouse.move(0, 0)
  await composer.fill(
    [
      "Проверь переносы в заголовке афиши.",
      "",
      "Летний фестиваль во дворе музея",
      "Суббота, 12 июля",
      "Вход со стороны набережной",
      "",
      "Макет " + "a8f4b190".repeat(12),
      "",
      "Сверь отступы между строками.",
      "Покажи результат в таблице.",
      "toil 5",
    ].join("\n")
  )
  await composer.press("Enter")
  await expect(log.getByRole("table")).toBeVisible()
  await expect(log.getByRole("button", { name: "Show more" })).toBeVisible()
  await checkAndCapture("task-reply")

  await composer.press("Control+Equal")
  await composer.press("Control+Equal")
  await expect(page.getByRole("status", { name: "Zoom" })).toBeHidden()
  await composer.fill("wait")
  await composer.press("Enter")
  await expect(log.getByText("Waiting.")).toBeVisible()
  await agentSays(window, "send", {
    harness: "fake",
    text: "Проверь заголовок\n\nВнеси правки в notes.md через edit.",
  })
  const sent = log.getByRole("group", { name: /^Asked / })
  await expect(sent.locator("[data-slot=sent-stands]")).toHaveText("Answered")
  await composer.fill("Спасибо")
  await composer.press("Enter")
  const other = log.locator("[data-slot=bubble-content]").filter({
    has: page.getByRole("button", { name: /Answered by/ }),
  })
  const preview = other.getByRole("button", { name: "I edited notes.md." })
  await expect(preview).toHaveAttribute("aria-expanded", "false")
  await preview.press("Enter")
  const words = other.locator("[data-quotable]")
  await expect(words).toHaveText("I edited notes.md.")
  const writer = other.getByRole("button", { name: /Answered by/ })
  expect(await zoomOf(words)).toBeCloseTo(1.25)
  expect(await zoomOf(writer)).toBe(1)
  expect(await zoomOf(composer)).toBe(1)
  await expect(words).toBeInViewport({ ratio: 0.99 })
  await checkAndCapture("task-exchange-large")
})
