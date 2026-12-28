/**
 * The composer in the new window (#3808): one round button, what it does
 * in its tooltip, any other state in the empty field's words, and Esc in
 * the chat's last line. Its pictures are `next-composer-*.png`, wide and
 * narrow, in the dark and the light.
 */
import { join } from "node:path"
import {
  expect,
  type Locator,
  type Page,
  test,
  type WebSocketRoute,
} from "@playwright/test"
import { type Arc, newArc, put, withArc } from "./arc"
import {
  answersLate,
  cardTask,
  draftTask,
  hold,
  nextCard,
  pictures,
  scratchTask,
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
  window = await startWindow({
    // In the box, whose look this holds (#5707).
    files: { "config/agents.toml": 'message-box = "in"\n' },
  })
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
  const tile = card.locator("[data-dock=tile] [data-slot=composer-box]")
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

async function waitingPair() {
  window = await startWindow()
  const { card, composer } = await cardTask(window, "wait")
  await expect(card.getByText("Waiting.")).toBeVisible()
  const queue = card.getByRole("list", { name: "Waiting messages" })
  for (const text of ["Review", "Build"]) {
    await composer.fill(text)
    await composer.press("ControlOrMeta+Enter")
    await expect(queue.getByText(text, { exact: true })).toBeVisible()
  }
  const rows = queue.getByRole("listitem")
  const edit = queue.getByRole("textbox", { name: "Waiting message" })
  return { card, composer, rows, edit, keyboard: window.page.keyboard }
}

for (const project of ["Work", "No Project"])
  test(`what is typed while a new Task's first message goes stays in its box, and what went does not, in ${project} (#4066)`, async () => {
    window = await startWindow()
    const { page } = window
    await (project === "Work" ? draftTask : scratchTask)(window)
    const { box, button } = composerOf(nextCard(page))
    await box.fill("hello")
    // A comment on a file's lines, as Files leaves it in the draft.
    const commented = () =>
      page.evaluate(() => {
        const draft = "banda.agents.draft."
        const key = Object.keys(localStorage)
          .find((key) => key.startsWith(`${draft}new-`))
          ?.slice(draft.length)
        if (!key) return false
        const one = { id: "c1", path: "a.ts", lines: [2, 3], comment: "Why?" }
        const all = JSON.stringify({ [key]: [one] })
        localStorage.setItem("banda.agents.draft-comments", all)
        return true
      })
    await expect.poll(commented).toBe(true)
    const answers = await answersLate(page, "agents.send")
    await page.reload()
    const comments = nextCard(page).getByRole("list", { name: "Comments" })
    await expect(comments).toBeVisible()
    await expect(box).toHaveText("hello")

    await box.press("Enter")
    await expect.poll(answers.held).toBe(1)
    await expect(button("Send")).toBeDisabled()
    await box.press("ControlOrMeta+End")
    await box.pressSequentially(" and the docs")
    answers.release()
    await expect(nextCard(page).getByText("You said: hello")).toBeVisible()
    await expect(box).toHaveText("hello and the docs")
    await expect(comments).toHaveCount(0)
    // It is the Task's own draft, and its Send sends it.
    await box.press("Enter")
    await expect(
      nextCard(page).getByText("You said: hello and the docs")
    ).toBeVisible()
    await expect(box).toHaveText("")
  })

test("an Agent picked while No Project's draft makes its Project stays picked (#4072)", async () => {
  window = await startWindow({ other: true })
  const { page } = window
  const { thread: draft } = await scratchTask(window)
  const card = nextCard(page)
  const to = (name: string) =>
    card.getByRole("textbox", { name: `Message to ${name}` })
  const buffer = await page.screenshot()
  const release = await hold(page, "projects.create")
  await draft
    .locator('input[type="file"]')
    .setInputFiles({ name: "shot.png", mimeType: "image/png", buffer })
  await draft.getByRole("button", { name: "Account: Fake AI" }).click()
  await page.getByRole("button", { name: /^Other AI/ }).click()
  await expect(to("Other AI")).toBeVisible()
  expect(await release()).toBe(1)
  // The image is there once the Project is.
  await expect(draft.getByRole("button", { name: "Send" })).toBeEnabled()
  await to("Other AI").press("Enter")
  await expect(
    card.getByRole("log").getByRole("button", { name: "Quick Look shot.png" })
  ).toBeVisible()
  await expect(to("Other AI")).toBeVisible()
})

test("switching waiting messages keeps each edit until Save or Cancel (#4501)", async () => {
  const { composer, rows, edit } = await waitingPair()
  const first = rows.first()
  const last = rows.last()
  const change = (row: Locator) =>
    row.getByRole("button", { name: "Edit" }).click()
  await composer.press("ArrowUp")
  await expect(edit).toHaveValue("Build")
  await edit.fill("Build for Linux")
  await change(first)
  await expect(last.getByText("Build", { exact: true })).toBeVisible()
  await edit.fill("Review the tests")
  await change(last)
  await expect(edit).toHaveValue("Build for Linux")
  await last.getByRole("button", { name: "Cancel" }).click()
  await change(last)
  await expect(edit).toHaveValue("Build")
  await change(first)
  await expect(edit).toHaveValue("Review the tests")
  await first.getByRole("button", { name: "Save" }).click()
  await expect(first.getByText("Review the tests")).toBeVisible()
  await first.getByRole("button", { name: "Remove" }).click()
  await expect(rows).toHaveCount(1)
  await change(last)
  await expect(edit).toHaveValue("Build")
})

test("after Up, Escape and Enter give the Message box the next words (#4501)", async () => {
  const { card, composer, rows, edit, keyboard } = await waitingPair()
  await composer.press("ArrowUp")
  await expect(edit).toBeFocused()
  await edit.fill("Discard this")
  await composer.click()
  await expect(composer).toBeFocused()
  await composer.press("ArrowUp")
  await expect(edit).toBeFocused()
  await expect(edit).toHaveValue("Discard this")
  await edit.press("Escape")
  await expect(composer).toBeFocused()
  await expect(rows.last().getByText("Build")).toBeVisible()
  await keyboard.press("ArrowUp")
  // Check focus in the same frame, before even a local machine can reply.
  await edit.fill("")
  const returned = await edit.evaluate((field) => {
    field.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Enter",
        bubbles: true,
        cancelable: true,
      })
    )
    return document.activeElement?.getAttribute("aria-label")
  })
  expect(returned).toBe("Message to Fake AI")
  await expect(card.getByRole("alert")).toContainText("needs some text")
  await expect(edit).toBeFocused()
  await edit.fill("Keep this")
  await edit.press("Shift+Enter")
  await keyboard.type("and this")
  await expect(edit).toHaveValue("Keep this\nand this")
  await edit.press("Enter")
  await keyboard.type("Next")
  await expect(rows.last()).toContainText("Keep this and this")
  await expect(composer).toBeFocused()
  await expect(composer).toHaveText("Next")
})

/** What the empty field says of arc's Task while arc takes a message. */
const TO_ARC = "Write to Fake AI on arc. @ files, / commands, $ skills"

/** The new window with a Task of arc's open, and its composer. */
async function onArc() {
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
  return { page, card, ...composerOf(card) }
}

/** From the page's next load, `cut` ends its connections to arc and holds
 * each new one before arc's welcome, as a slow road does, until the
 * returned function lets them go. */
async function slowly(page: Page) {
  let hold = false
  const ofArc = new Set<WebSocketRoute>()
  const held: (() => void)[] = []
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    engine.onMessage((message) => {
      const { type, named } = JSON.parse(String(message)) as {
        type?: string
        named?: { name?: string }
      }
      const welcome = type === "welcome" && named?.name === "arc"
      if (welcome) ofArc.add(socket)
      if (welcome && hold) held.push(() => socket.send(message))
      else socket.send(message)
    })
  })
  return {
    cut: async () => {
      hold = true
      for (const socket of ofArc) await socket.close()
      return () => {
        hold = false
        for (const send of held.splice(0)) send()
      }
    },
  }
}

test("while the Task's machine is away the field says so and the message waits for it by the same button (#3808)", async () => {
  // A silent link is ended in up to 45 s at a door, two of the page's own
  // pings unanswered (`PING`), and comes back after.
  test.setTimeout(180_000)
  const { card, box, button, says } = await onArc()
  await says(TO_ARC)

  arc!.blackhole(true)
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "arc is away. Yours goes when it is back.",
    { timeout: 60_000 }
  )
  await pictures(window!, "next-composer-away")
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

  arc!.blackhole(false)
  await expect(card.getByText("You said: back again")).toBeVisible({
    timeout: 90_000,
  })
  await says(TO_ARC)
})

test("while the Task's machine connects, Enter takes the message, and it goes by itself, once (#5363)", async () => {
  test.setTimeout(120_000)
  const { page, card, box, button, says } = await onArc()
  const road = await slowly(page)
  await page.reload()
  await says(TO_ARC)
  const release = await road.cut()
  await says("Connecting to arc. Your message waits for it.")
  // A mode picked now would go beside the message: it goes now or not.
  await button("Mode: Manual").click()
  await page.getByRole("menuitemradio", { name: /Bypass permissions/ }).click()
  await expect(
    page.getByText("Connecting to arc: the change was not sent.")
  ).toBeVisible()
  await expect(button("Mode: Manual")).toBeVisible()
  // Nor does a question for the side chat wait: its words stay.
  await box.fill("/side why did this fail?")
  await box.press("Enter")
  await expect(
    page.getByText("/side cannot go yet. Send it once arc is back.")
  ).toBeVisible()
  await expect(box).toHaveText("/side why did this fail?")
  // Nor one picked in the list.
  await box.fill("/plan")
  await expect(box).toHaveAttribute("aria-haspopup", "listbox")
  await box.press("Enter")
  await expect(
    page.getByText("/plan cannot go yet. Send it once arc is back.")
  ).toBeVisible()
  await expect(box).toHaveText("/plan")
  await box.fill("and once more")
  await expect(button("Send when back")).toBeEnabled()
  await box.press("Enter")
  await expect(box).toHaveText("")
  const waits = card.getByRole("list", { name: "Waiting for arc" })
  await expect(waits).toContainText("and once more")
  await expect(waits).toContainText(/Waits for arc · until \S+/)
  await expect(waits.getByRole("button", { name: "Edit" })).toBeVisible()
  await expect(waits.getByRole("button", { name: "Cancel" })).toBeVisible()
  await pictures(window!, "next-composer-connecting")

  release()
  await expect(card.getByText("You said: and once more")).toBeVisible({
    timeout: 30_000,
  })
  await expect(waits).toHaveCount(0)
  await expect(card.getByText("You said: and once more")).toHaveCount(1)
  await says(TO_ARC)
})
