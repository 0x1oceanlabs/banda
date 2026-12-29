/**
 * The message box is one, in a Task, an Arc and a New Task (#5762): the
 * words over the whole width, and the controls in a row at its foot. Its
 * parts stand in the same places in each, to the pixel, and stay there.
 */
import { expect, type Locator, test } from "@playwright/test"
import {
  arcOf,
  cardTask,
  FOLDED,
  footWhole,
  leaveSidebar,
  lineOf,
  nextCard,
  send,
  startWindow,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

const boxOf = (card: Locator) => {
  const form = card.locator("form:has([data-slot=composer-box]):visible")
  return {
    form,
    box: form.locator("[data-slot=composer-box]"),
    model: form.getByRole("button", { name: /^Model: / }),
  }
}

const edges = async (at: Locator) => {
  const box = (await at.boundingBox())!
  return { top: box.y, bottom: box.y + box.height, height: box.height }
}

type Places = Awaited<ReturnType<typeof places>>

/** Where each part of the message box in `card` stands, from the box's
 * left and bottom edges, as it is drawn: the words by their text, the +
 * by its sign's line. */
const places = (card: Locator) =>
  boxOf(card).form.evaluate((form) => {
    const box = form
      .querySelector("[data-slot=composer-box]")!
      .getBoundingClientRect()
    const at = (one: Element | null) => {
      if (!one) throw new Error("a part of the message box is missing")
      const { left, right, top, bottom } = one.getBoundingClientRect()
      // To a hundredth: a draft's box stands at a part of a pixel.
      const off = (by: number) => Math.round(by * 100) / 100
      return {
        left: off(left - box.left),
        right: off(box.right - right),
        top: off(box.bottom - top),
        bottom: off(box.bottom - bottom),
      }
    }
    const button = (name: string) =>
      form.querySelector(`button[aria-label^='${name}']`)
    const add = button("Add files")
    const bar = add!.querySelector("path")!.getBoundingClientRect()
    return {
      width: box.width,
      height: box.height,
      words: at(form.querySelector("[role=textbox] p")),
      add: at(add),
      // A path's box leaves out its line, 2 of the sign's 24 wide.
      sign: Math.round((bar.left - 16 / 24 - box.left) * 100) / 100,
      mode: at(button("Mode: ")),
      shield: at(button("Mode: ")!.querySelector("path")),
      // A New Task's stands in the model's control, a started one's in its own.
      who: at(form.querySelector("button [role=img]")),
      model: at(form.querySelector("[data-model-name]")),
      button: at(button("Send") ?? button("Stop")),
    }
  })

test("a Task's, an Arc's and a New Task's message box have the same places, to the pixel, wide and narrow (#5762)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  const widths = [1440, 728, 390]
  const seen = async (card: Locator) => {
    const all = []
    for (const width of widths) {
      await page.setViewportSize({ width, height: 900 })
      await expect(boxOf(card).model).toBeVisible()
      // A button's inside follows the width over a few frames.
      let now = await places(card)
      await expect(async () => {
        const before = now
        await page.waitForTimeout(100)
        now = await places(card)
        expect(now).toEqual(before)
      }).toPass()
      all.push(now)
    }
    await page.setViewportSize({ width: 1440, height: 900 })
    return all
  }
  const task = await seen(card)
  for (const one of task) {
    const { width, words, add, sign, button, mode, shield, who, model } = one
    // The +'s drawn left edge is on the words', its middle at 22, under
    // the sign of the line over the box.
    expect(Math.abs(sign - words.left)).toBeLessThan(1)
    expect(add.left + 14).toBe(22)
    // Send is as far from the right edge as from the bottom, and the
    // words stand over the whole width, 8 over the controls.
    expect(button.right).toBe(8)
    expect(button.bottom).toBe(8)
    expect(Math.abs(words.right - words.left)).toBeLessThan(1)
    expect(words.bottom - button.top).toBe(8)
    // Access is its icon alone at every width, as far from the account's
    // sign as that is from the model's name: no hole where a word was. A
    // path's box leaves out half its line, 1 of the icon's 24.
    const before = who.left + shield.right - 16 / 24 - width
    const after = model.left + who.right - width
    expect(Math.abs(before - after)).toBeLessThan(0.5)
    expect(mode.top - mode.bottom).toBe(28)
    expect(width - mode.left - mode.right).toBe(28)
  }

  await page.keyboard.press("Alt+Enter")
  const draft = nextCard(page).getByRole("region", { name: "New", exact: true })
  await expect(boxOf(draft).model).toBeVisible()
  const fresh = await seen(draft)
  await send(window, "banda arc")
  const arc = await arcOf(window, "banda arc")
  await expect(boxOf(arc).model).toBeVisible()
  const talk = await seen(arc)
  // A New Task's row lets the effort's word go sooner, as it says where it
  // starts too (ADR 0231): in the narrowest what is left of it stands
  // further right.
  const still = ({ width, height, words, add, sign, button }: Places) => ({
    width,
    height,
    words,
    add,
    sign,
    button,
  })
  expect(fresh.slice(0, 2)).toEqual(task.slice(0, 2))
  expect(still(fresh[2]!)).toEqual(still(task[2]!))
  expect(talk).toEqual(task)
})

test("the message box's row stays put as words come, as a turn starts and Send becomes Stop, and from a Task to an Arc (#5762)", async () => {
  window = await startWindow()
  const { page } = window
  await cardTask(window, "banda arc")
  const { card, composer } = await cardTask(window)
  await page.setViewportSize({ width: 728, height: 900 })
  const row = (card: Locator) =>
    boxOf(card).form.evaluate((form) => {
      const at = (name: string) => {
        const one = form.querySelector(`button[aria-label^='${name}']`)
        if (!one) return undefined
        const { x, y, width, height } = one.getBoundingClientRect()
        return { x, y, width, height }
      }
      return {
        add: at("Add files"),
        mode: at("Mode: "),
        who: at("Account: "),
        model: at("Model: "),
        button: at("Send") ?? at("Stop"),
      }
    })
  const empty = await row(card)
  const { form, box } = boxOf(card)
  const low = (await edges(box)).height
  await composer.fill("one\ntwo\nthree")
  await expect.poll(async () => (await edges(box)).height).toBeGreaterThan(low)
  expect(await row(card)).toEqual(empty)
  // So with a picture on top, which goes with the message as before.
  await form.locator('input[type="file"]').setInputFiles({
    name: "shot.png",
    mimeType: "image/png",
    buffer: await page.screenshot(),
  })
  const shot = form.getByRole("button", { name: "Quick Look shot.png" })
  await expect(shot).toBeVisible()
  expect((await edges(shot)).bottom).toBeLessThan((await edges(composer)).top)
  expect(await row(card)).toEqual(empty)

  // The draft and its picture wait while an Arc is open, whose row is in
  // the same place.
  await page.setViewportSize({ width: 1440, height: 900 })
  const arc = await arcOf(window, "banda arc")
  await page.setViewportSize({ width: 728, height: 900 })
  await expect(boxOf(arc).model).toBeVisible()
  expect(await row(arc)).toEqual(empty)
  await page.setViewportSize({ width: 1440, height: 900 })
  await lineOf(page, "hello").click()
  await leaveSidebar(page)
  await page.setViewportSize({ width: 728, height: 900 })
  await expect(shot).toBeVisible()
  await expect(composer).toContainText("three")
  await form.getByRole("button", { name: "Remove shot.png" }).click()

  // Enter sends, ■ stands where ↑ did, and stops.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(card.getByText("Waiting.")).toBeVisible()
  const stop = form.getByRole("button", { name: "Stop", exact: true })
  await expect(stop).toBeVisible()
  expect(await row(card)).toEqual(empty)
  await stop.click()
  await expect(stop).toBeHidden()
  expect(await row(card)).toEqual(empty)
})

test("in a box of 320 nothing is cut, with Plan on and the context shown, and under 280 the controls fold, the same in a Task and an Arc (#5762)", async () => {
  window = await startWindow()
  const { page } = window
  await cardTask(window, "banda arc")
  const { card, composer } = await cardTask(window)
  /** The window at the width that gives the box `width`. */
  const boxAt = async (box: Locator, width: number) => {
    const wide = async () => (await box.boundingBox())!.width
    // The room beside the box differs by the window's width.
    await expect(async () => {
      const outside = (await page.evaluate(() => innerWidth)) - (await wide())
      await page.setViewportSize({ width: width + outside, height: 900 })
      await expect.poll(wide, { timeout: 1000 }).toBe(width)
    }).toPass()
  }
  const ready = async (card: Locator, words: Locator) => {
    const { form, box, model } = boxOf(card)
    await words.fill("later")
    await words.press("Enter")
    await expect(
      form.getByRole("meter", { name: "Context used" })
    ).toBeVisible()
    await words.press("Shift+Tab")
    await expect(form.getByRole("button", { name: "Plan" })).toBeVisible()
    await footWhole(form)
    await page.setViewportSize({ width: 438, height: 900 })
    for (const width of [390, 320, 304, 280]) {
      await boxAt(box, width)
      await expect(model).toBeVisible()
      await footWhole(form)
    }
    await boxAt(box, 279)
    await expect(form.getByRole("button", { name: FOLDED })).toBeVisible()
    await expect(model).toBeHidden()
    await footWhole(form)
    await page.setViewportSize({ width: 1440, height: 900 })
  }
  await ready(card, composer)
  const arc = await arcOf(window, "banda arc")
  await ready(arc, arc.getByRole("textbox", { name: "Message to Fake AI" }))
})
