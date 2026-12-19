/**
 * The composer in the new window (#3808): one round button, what it does
 * in its tooltip, any other state in the empty field's words, and Esc in
 * the chat's last line. Its pictures are `next-composer-*.png`, wide and
 * narrow, in the dark and the light.
 */
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import { type Arc, newArc, put, withArc } from "./arc"
import {
  cardTask,
  pictures,
  sidebarOf,
  startWindow,
  type Window,
} from "./window"

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  window = arc = stopArc = undefined
})

/** The composer of the Task in the new window's card, and its button as it
 * reads now, always the one. */
function composerOf(card: Locator) {
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  return {
    box,
    button: (name: string) => card.getByRole("button", { name, exact: true }),
    says: (words: string) =>
      expect(box).toHaveAttribute("aria-placeholder", words),
  }
}

test("one round button sends, steers, queues and stops; the field and the chat's last line say the rest (#3808)", async () => {
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  const { box, button, says } = composerOf(card)
  await expect(card.getByText("You said: hello")).toBeVisible()
  await says("Write to Fake AI. @ files, / commands, $ skills")
  await expect(button("Send")).toHaveAttribute("data-tip", "Send · Return")
  const arrow = await button("Send").innerHTML()

  // Its corner is the card's, and the button stands 6 px from it.
  const radius = (at: Locator) =>
    at.evaluate((element) => getComputedStyle(element).borderTopLeftRadius)
  const tile = card.locator("[data-dock=tile] form > div").last()
  expect(await radius(tile)).toBe(await radius(card))
  const [outer, inner] = await Promise.all([
    tile.boundingBox(),
    button("Send").boundingBox(),
  ])
  const line = 1
  expect(outer!.x + outer!.width - inner!.x - inner!.width).toBe(6 + line)
  expect(outer!.y + outer!.height - inner!.y - inner!.height).toBe(6 + line)

  // At work with nothing written: ■, and Esc is said in the last line.
  await box.fill("wait here")
  await box.press("Enter")
  await expect(card.getByText("Waiting.")).toBeVisible()
  await says("Steer this thread…")
  await expect(button("Stop")).toHaveAttribute("data-tip", "Stop · Esc")
  const esc = card.getByText("Esc to stop")
  const working = card.getByText(/^Working for/)
  await page.mouse.move(0, 0)
  await expect(working).toBeVisible()
  await expect(esc).toBeHidden()
  await working.hover()
  await expect(esc).toBeVisible()
  // Only where Esc stops it: not from the chat.
  await card.getByText("Waiting.").click()
  await expect(box).not.toBeFocused()
  await working.hover()
  await expect(esc).toBeHidden()
  await box.click()
  await working.hover()
  await expect(esc).toBeVisible()
  await pictures(window, "next-composer-works")

  // The list takes Esc until it closes. Keep the pointer still and
  // check the hint with the field, before the next tick of the clock.
  await working.hover()
  await box.fill("/")
  await expect(box).toHaveAttribute("aria-haspopup", "listbox")
  expect(await esc.isVisible()).toBe(false)
  await box.press("Escape")
  await expect(box).not.toHaveAttribute("aria-haspopup", "listbox")
  expect(await esc.isVisible()).toBe(true)

  // Written: ↑ again, whichever way Enter sends; nothing beside it.
  await box.fill("keep this")
  await expect(button("Steer")).toHaveAttribute(
    "data-tip",
    "Steer · Return, Queue · Ctrl+Return"
  )
  expect(await button("Steer").innerHTML()).toBe(arrow)
  await expect(card.getByText("Esc stops")).toHaveCount(0)
  await pictures(window, "next-composer-written")
  window.banda("settings", "set", "agents.toml", "enter", "queue")
  await expect(button("Queue")).toHaveAttribute(
    "data-tip",
    "Queue · Return, Steer · Ctrl+Return"
  )
  expect(await button("Queue").innerHTML()).toBe(arrow)
  await box.fill("")
  await says("Write what comes next…")

  await box.press("Escape")
  await expect(card.getByText("Stopped.", { exact: true })).toBeVisible()
  await expect(esc).toHaveCount(0)

  // A Question's Esc says no, so the last line does not say it stops.
  await box.fill("please ask first")
  await box.press("Enter")
  await expect(card.getByRole("group", { name: "Run a check" })).toBeVisible()
  await says("Answer above, or write to say no")
  await expect(esc).toHaveCount(0)
  await expect(button("Stop")).toHaveAttribute("data-tip", "Stop")
  await pictures(window, "next-composer-asks")
})

test("while the Task's machine is away the field says so and the message waits for it by the same button (#3808)", async () => {
  arc = newArc()
  stopArc = await arc.start()
  const there = join(arc.code.arc, "banda")
  put(arc.disk(there), { "README.md": "banda\n" })
  const project = JSON.parse(arc.banda("project", "add", there)).ok.id as string
  arc.send(project, "Bench window tests")
  await expect
    .poll(() => arc!.states(project))
    .toEqual([["Bench window tests", "done"]])
  window = await withArc(arc)
  const { page } = window
  const task = sidebarOf(page).getByRole("option", {
    name: /^Bench window tests,/,
  })
  // The page answers the key once it has arc's list.
  await expect(task).toBeVisible()
  await task.click()
  const card = page.locator("[data-next-card]")
  const { box, button, says } = composerOf(card)
  await says("Write to Fake AI on arc. @ files, / commands, $ skills")

  arc.blackhole(true)
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "arc is away. Yours goes when it is back.",
    { timeout: 30_000 }
  )
  await pictures(window, "next-composer-away")
  await box.fill("back again")
  const send = button("Send when back")
  await expect(send).toHaveText("")
  await expect(send).toHaveAttribute(
    "data-tip",
    /^Sends once arc is back, until /
  )
  await send.click()
  await expect(card.getByText("back again")).toBeVisible()
  await expect(box).toHaveText("")

  arc.blackhole(false)
  await expect(card.getByText("You said: back again")).toBeVisible({
    timeout: 30_000,
  })
  await says("Write to Fake AI on arc. @ files, / commands, $ skills")
})
