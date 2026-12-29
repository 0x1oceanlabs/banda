/**
 * The message box is one, in a Task, an Arc and a New Task (#5762): the
 * words over the whole width, and the controls in a row at its foot. Its
 * parts stand in the same places in each, to the pixel, and stay there.
 * `agents.toml`'s `message-box` still has the other look: a quiet line
 * under a box of one row (#5707). Its pictures are
 * `next-message-box-*.png`.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  arcOf,
  call,
  cardTask,
  FOLDED,
  footWhole,
  leaveSidebar,
  lineOf,
  nextCard,
  pictures,
  send,
  sidebarOf,
  startWindow,
  textOf,
  threadNamed,
  toSection,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** The look with its controls in a line under the box (#5707). */
const UNDER = { "config/agents.toml": 'message-box = "under"\n' }

const boxOf = (card: Locator) => {
  const form = card.locator("form[data-box]:visible")
  return {
    form,
    box: form.locator("[data-slot=composer-box]"),
    line: form.locator("[data-slot=composer-under]"),
    model: form.getByRole("button", { name: /^Model: / }),
    send: form.getByRole("button", { name: "Send" }),
    add: form.getByRole("button", { name: "Add files" }),
  }
}

/** The model's name stands under the box's words. */
async function namedUnderWords(form: Locator) {
  const left = async (one: Locator) => (await one.boundingBox())!.x
  const name = form.locator("[data-model-name]")
  const words = form.getByRole("textbox")
  expect(Math.abs((await left(name)) - (await left(words)))).toBeLessThan(1)
}

const edges = async (at: Locator) => {
  const box = (await at.boundingBox())!
  return { top: box.y, bottom: box.y + box.height, height: box.height }
}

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
      return {
        left: left - box.left,
        right: box.right - right,
        top: box.bottom - top,
        bottom: box.bottom - bottom,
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
  const draft = nextCard(page).getByRole("region", { name: "New Task" })
  await expect(boxOf(draft).model).toBeVisible()
  const fresh = await seen(draft)
  await send(window, "banda arc")
  const arc = await arcOf(window, "banda arc")
  await expect(boxOf(arc).model).toBeVisible()
  const talk = await seen(arc)
  expect(fresh).toEqual(task)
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

test("the message box's model and access stand in the box or under it, as Settings says, in every open Task at once (#5707)", async () => {
  window = await startWindow({
    files: { "config/agents.toml": 'message-box = "in"\n' },
  })
  const { page, dir } = window
  const { card, composer } = await cardTask(window)
  const { form, box, line, model, send: button, add } = boxOf(card)

  // In the box, as it was: no line under it, the model in the box.
  await expect(form).toHaveAttribute("data-box", "in")
  await expect(line).toHaveCount(0)
  await expect(model).toBeVisible()
  const tall = await edges(box)
  expect((await edges(model)).bottom).toBeLessThan(tall.bottom)

  await pictures(window, "next-message-box-in", [1440, 390])

  // Settings, Agents: the row, its words and its two values.
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "Agents")
  const row = settings.locator('[data-key="message-box"]')
  await expect(row).toContainText("Message box")
  await expect(row).toContainText("Where the model and access stand.")
  await expect(row.getByRole("radio", { name: "In the box" })).toHaveAttribute(
    "aria-checked",
    "true"
  )
  await row.getByRole("radio", { name: "Under the box" }).click()
  await expect
    .poll(() => textOf(join(dir, "config/agents.toml")))
    .toMatch(/^message-box = "under"$/m)
  await page.keyboard.press("Escape")
  await expect(settings).toBeHidden()

  // Under the box, at once: one row in the box, the model under it.
  await expect(form).toHaveAttribute("data-box", "under")
  await expect(line).toBeVisible()
  const low = await edges(box)
  expect(low.height).toBeLessThan(tall.height)
  expect((await edges(model)).top).toBeGreaterThanOrEqual(low.bottom)
  for (const inside of [add, button]) {
    const at = await edges(inside)
    expect(at.top).toBeGreaterThan(low.top)
    expect(at.bottom).toBeLessThan(low.bottom)
  }
  // The line is compact: 4 px under the box, 24 high, 6 over the dock's
  // edge; the Agent's sign stands under the box's +.
  const under = (await line.boundingBox())!
  expect(under.y - low.bottom).toBe(4)
  expect(under.height).toBe(24)
  const dock = (await card.locator("[data-dock=tile]").boundingBox())!
  expect(dock.y + dock.height - under.y - under.height).toBe(6)
  const middle = async (one: Locator) => {
    const box = (await one.boundingBox())!
    return box.x + box.width / 2
  }
  const who = line.getByRole("button", { name: /^Account: / })
  expect(Math.abs((await middle(who)) - (await middle(add)))).toBeLessThan(1.5)
  await namedUnderWords(form)
  expect((await model.boundingBox())!.height).toBe(24)
  // The line is quiet: 12 px, and as wide as the box.
  await expect(model).toHaveCSS("font-size", "12px")
  expect((await line.boundingBox())!.width).toBe(
    (await box.boundingBox())!.width
  )

  // The same menu, from its new place: it opens from the control's left
  // edge, clear of the sidebar.
  await model.click()
  const menu = page.getByRole("menu").or(page.getByRole("dialog"))
  await expect(menu).toBeVisible()
  expect(
    Math.abs((await menu.boundingBox())!.x - (await model.boundingBox())!.x)
  ).toBeLessThan(2)
  await page.keyboard.press("Escape")

  // Long words grow the box down; + and Send stay at its last line, and
  // the line stays under it.
  await composer.fill(
    Array.from({ length: 6 }, (_, n) => `line ${n}`).join("\n")
  )
  const grown = await edges(box)
  expect(grown.height).toBeGreaterThan(low.height + 60)
  expect(grown.bottom - (await edges(button)).bottom).toBe(
    low.bottom - (await edges(button)).bottom + (grown.bottom - low.bottom)
  )
  expect((await edges(model)).top).toBeGreaterThanOrEqual(grown.bottom)
  await composer.fill("")

  // Its context, once known, ends the line.
  await composer.fill("later")
  await composer.press("Enter")
  const ring = line.getByRole("meter", { name: "Context used" })
  await expect(ring).toBeVisible()
  const ringAt = (await ring.boundingBox())!
  const lineAt = (await line.boundingBox())!
  expect(ringAt.x).toBeGreaterThan(lineAt.x + lineAt.width / 2)

  await pictures(window, "next-message-box-under", [1440, 728, 390])

  // A narrow column folds the line's controls into the one ⋯ (#4538).
  await page.setViewportSize({ width: 300, height: 900 })
  const more = form.getByRole("button", { name: FOLDED })
  if (await more.isVisible()) {
    await expect(model).toBeHidden()
    expect((await edges(more)).top).toBeGreaterThanOrEqual(
      (await edges(box)).bottom
    )
    await more.click()
    await expect(page.getByRole("button", { name: /^Model/ })).toBeVisible()
    await page.keyboard.press("Escape")
  }
  await page.setViewportSize({ width: 1440, height: 900 })

  // A new Task's draft has it too.
  await page.keyboard.press("Alt+Enter")
  const draft = nextCard(page).getByRole("region", { name: "New Task" })
  const fresh = boxOf(draft)
  await expect(fresh.form).toHaveAttribute("data-box", "under")
  await expect(fresh.model).toBeVisible()
  expect((await edges(fresh.model)).top).toBeGreaterThanOrEqual(
    (await edges(fresh.box)).bottom
  )
  await namedUnderWords(fresh.form)
  await pictures(window, "next-message-box-draft-under", [1440])

  // And an Arc: its controls stand in the line.
  await send(window, "banda arc")
  const id = threadNamed(window, "banda arc")!.id
  call(window, "agents.make_arc", { task: id, arc: true })
  await sidebarOf(page).locator("[data-arc]").click()
  await leaveSidebar(page)
  const arc = boxOf(page.locator("[data-next-card]"))
  await expect(arc.form).toHaveAttribute("data-box", "under")
  await expect(arc.model).toBeVisible()
  expect((await edges(arc.model)).top).toBeGreaterThanOrEqual(
    (await edges(arc.box)).bottom
  )
  await pictures(window, "next-message-box-arc-under", [1440, 390])

  // Back in the box, by the file, the Arc's too.
  writeFileSync(join(dir, "config/agents.toml"), 'message-box = "in"\n')
  await expect(arc.form).toHaveAttribute("data-box", "in")
  await expect(arc.line).toHaveCount(0)
  expect((await edges(arc.model)).bottom).toBeLessThan(
    (await edges(arc.box)).bottom
  )
  await pictures(window, "next-message-box-arc-in", [1440])
})

test("under the box, a picture and long words stand over its one row (#5707)", async () => {
  window = await startWindow({ files: UNDER })
  const { card, composer } = await cardTask(window)
  const { form, box, model } = boxOf(card)
  await expect(form).toHaveAttribute("data-box", "under")
  expect((await edges(model)).top).toBeGreaterThanOrEqual(
    (await edges(box)).bottom
  )
  // A picture it carries and words of many lines stand in the box, over
  // its one row's + and Send.
  const { page } = window
  await form.locator('input[type="file"]').setInputFiles({
    name: "shot.png",
    mimeType: "image/png",
    buffer: await page.screenshot(),
  })
  await composer.fill(
    "Compare the three offers:\n- Helsinki\n- Falkenstein\n- Nuremberg"
  )
  await expect(
    form.getByRole("button", { name: "Quick Look shot.png" })
  ).toBeVisible()
  expect((await edges(model)).top).toBeGreaterThanOrEqual(
    (await edges(box)).bottom
  )
  await pictures(window, "next-message-box-long", [1440, 390])
})

/** Where the two columns of each line of the dock stand, from the box's
 * left edge: the middle of its sign and the left of its words. */
const columns = (card: Locator) =>
  card.locator("form[data-box]:visible").evaluate((form) => {
    const dock = form.closest("[data-dock=tile]") ?? form
    const edge = form
      .querySelector("[data-slot=composer-box]")!
      .getBoundingClientRect().left
    const middle = (one: Element | null | undefined) => {
      if (!one) return undefined
      const { left, width } = one.getBoundingClientRect()
      return Math.round(left + width / 2 - edge)
    }
    const left = (one: Element | null | undefined) =>
      one ? Math.round(one.getBoundingClientRect().left - edge) : undefined
    const says = dock.querySelector("[data-ask-says]")
    return {
      box: [
        middle(form.querySelector("button[aria-label='Add files']")),
        left(form.querySelector("[role=textbox] p, [role=textbox]")),
      ],
      under: [
        middle(
          form.querySelector(
            "[data-slot=composer-under] button[aria-label^='Account'] svg"
          )
        ),
        left(form.querySelector("[data-model-name]")),
      ],
      over: says && [
        middle(says.parentElement!.querySelector("svg")),
        left(says),
      ],
    }
  })

test("the message box's lines share two columns, the sign's middle at 22 and the words at 46, in a Task and an Arc, with a line over the box and none (#5716)", async () => {
  window = await startWindow({ files: UNDER })
  const { page } = window
  const { card } = await cardTask(window)
  const AT = [22, 46]
  // A Task, with no line over its box.
  expect(await columns(card)).toEqual({ box: AT, under: AT, over: null })
  expect((await boxOf(card).box.boundingBox())!.height).toBe(44)

  // It asks, and the Question's card is in sight: still no line (ADR
  // 0230). More than the view holds, and the line stands over the box, on
  // the same two.
  const ask = (task: string, title = "Count seats, or machines?") =>
    call(window!, "agents.ask", {
      task,
      title,
      about: "The cards change their first line.",
      choices: [{ name: "Per seat", pick: true }, { name: "Per machine" }],
    })
  const many = (task: string) => {
    for (let i = 2; i <= 6; i++) ask(task, `Question number ${i}?`)
  }
  const hello = threadNamed(window, "hello")!.id
  ask(hello)
  await expect(card.locator("[data-ask]")).toBeVisible()
  expect(await columns(card)).toEqual({ box: AT, under: AT, over: null })
  many(hello)
  await expect(card.locator("[data-ask-says]")).toHaveText("6 questions")
  expect(await columns(card)).toEqual({ box: AT, under: AT, over: AT })
  await pictures(window, "next-message-box-columns", [1440, 390])

  // An Arc, the same.
  await send(window, "banda arc")
  const id = threadNamed(window, "banda arc")!.id
  call(window, "agents.make_arc", { task: id, arc: true })
  await sidebarOf(page).locator("[data-arc]").click()
  await leaveSidebar(page)
  const arc = page.locator("[data-next-card]")
  await expect(boxOf(arc).form).toHaveAttribute("data-box", "under")
  expect(await columns(arc)).toEqual({ box: AT, under: AT, over: null })
  // What it asks is on its desk, "For you", in sight beside the talk: no
  // line over its box.
  ask(id)
  await expect(arc.locator("[data-ask]:visible").first()).toBeVisible()
  expect(await columns(arc)).toEqual({ box: AT, under: AT, over: null })
  await pictures(window, "next-message-box-columns-arc", [1440, 390])
})
