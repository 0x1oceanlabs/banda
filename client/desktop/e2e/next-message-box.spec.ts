/**
 * The message box has two looks, and `agents.toml`'s `message-box` picks
 * one (#5707): the model and access in the box's own row, or in a quiet
 * line under a box of one row. The setting changes every open box at
 * once: a Task's, a new Task's draft's and an Arc's. Its pictures are
 * `next-message-box-*.png`.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  call,
  cardTask,
  leaveSidebar,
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

/** The ⋯ the controls fold into under 14rem (#4538). */
const FOLDED = "Mode, account and model"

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

  // And an Arc: its controls stand in the line, its ⋯ at the end holds
  // its facts.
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
  await arc.form.getByRole("button", { name: FOLDED }).click()
  await expect(page.getByLabel("About this Arc")).toBeVisible()
  await page.keyboard.press("Escape")
  await pictures(window, "next-message-box-arc-under", [1440, 390])

  // Back in the box, by the file: the Arc's is one row with its ⋯, as
  // it was.
  writeFileSync(join(dir, "config/agents.toml"), 'message-box = "in"\n')
  await expect(arc.form).toHaveAttribute("data-box", "in")
  await expect(arc.line).toHaveCount(0)
  await expect(arc.model).toBeHidden()
  await pictures(window, "next-message-box-arc-in", [1440])
})

test("with no word of the Person's, the model stands under the box (#5707)", async () => {
  window = await startWindow()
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
  window = await startWindow()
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
