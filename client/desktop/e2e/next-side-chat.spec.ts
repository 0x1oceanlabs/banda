/**
 * A Task's side chat in the new window (ADR 0209, #4912): opened from the
 * card's + and by `/side`, it is a tab of its Task's card whose Agent
 * knows the Task, and the Task hears none of it. Its pictures are
 * `next-side-chat-*.png`.
 */
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import { type Arc, newArc, put, withArc } from "./arc"
import {
  addWork,
  call,
  pictures,
  sidebarOf,
  threadNamed,
  cardTask,
  draftTask,
  GLASS,
  startWindow,
  wallpaper,
  type Window,
} from "./window"

let window: Window
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined
test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  arc = stopArc = undefined
})

test("Side chat quotes the selected reply once in the side draft, through its button, menu and key", async () => {
  window = await startWindow()
  const { page } = window
  await page.setViewportSize({ width: 1440, height: 900 })
  const { thread, composer } = await draftTask(window)
  await composer.fill("Keep **both** layouts.\n\nCheck `layout.ts`.")
  await composer.press("Enter")
  const reply = thread.locator("[data-quotable]")
  const first = reply.locator("p").first()
  const last = reply.locator("p").last()
  await expect(last).toHaveText("Check layout.ts.")
  await composer.fill("Keep my draft.")
  const side = page.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  const tab = page.getByRole("tab", { name: "Side chat" })
  const select = (line: typeof first) =>
    line.evaluate((el) => {
      if (document.activeElement instanceof HTMLElement)
        document.activeElement.blur()
      document.getSelection()!.selectAllChildren(el)
    })
  await select(first)
  const ask = thread.getByRole("button", { name: "Ask in side chat" })
  await expect(ask).toBeVisible()
  await ask.click()
  await expect(box).toBeFocused()
  await expect(box.locator("blockquote strong")).toHaveText("both")
  await page.keyboard.type("Why?")
  await expect(box.locator("blockquote")).toHaveText(
    "You said: Keep both layouts."
  )
  await expect(composer).toHaveText("Keep my draft.")
  await expect(box).toContainText("Why?")
  await expect(side.getByRole("log")).not.toContainText("Keep both")

  // The same tab takes another quote without losing the question.
  await last.locator("code").click({ clickCount: 3 })
  await expect(ask).toBeVisible()
  await last.locator("code").click({ button: "right" })
  const action = page.getByRole("menuitem", { name: "Ask in side chat" })
  await expect(action).toBeVisible()
  await expect(ask).toBeHidden()
  await action.click()
  await expect(box.locator("blockquote code")).toHaveText("layout.ts")
  await expect(box.locator("blockquote")).toHaveCount(2)
  await expect(box).toContainText("Why?")
  await expect(box).toBeFocused()
  await expect(tab).toHaveCount(1)
  await expect(composer).toHaveText("Keep my draft.")
  await tab.click({ button: "middle" })
  await expect(side).toHaveCount(0)
  await expect(composer).toHaveText("Keep my draft.")

  // On a narrow card the side chat takes the front. Its draft survived
  // closing. Selected words in the editor belong to that draft.
  await page.setViewportSize({ width: 390, height: 844 })
  await composer.press("ControlOrMeta+a")
  await composer.press("ControlOrMeta+Shift+s")
  await expect(box).toBeFocused()
  await expect(box.locator("blockquote")).toHaveCount(2)
  await expect(box).not.toContainText("Keep my draft.")
  await tab.click({ button: "middle" })
  await expect(first).toBeVisible()
  await select(first)
  await expect(ask).toBeInViewport({ ratio: 1 })
  await page.keyboard.press("ControlOrMeta+Shift+s")
  await expect(box).toBeFocused()
  await expect(box.locator("blockquote")).toHaveCount(3)
  await expect(box).toContainText("Why?")
  await expect(side.getByRole("log")).not.toContainText("Keep both")
  await box.press("ControlOrMeta+a")
  await page.keyboard.type("remember pears")
  await box.press("Enter")
  const response = side.locator("[data-quotable]")
  await expect(response).toHaveText("I will remember pears.")
  await select(response)
  await expect(
    side.getByRole("button", { name: "Quote", exact: true })
  ).toBeVisible()
  await expect(
    side.getByRole("button", { name: "Ask in side chat" })
  ).toHaveCount(0)
  await tab.click({ button: "middle" })
  await expect(composer).toHaveText("Keep my draft.")
  await expect(thread.getByRole("log")).not.toContainText("pears")
})

test("a side chat opens as a tab of its Task's card, knows the Task, and leaves its chat and Task count unchanged", async () => {
  window = await startWindow()
  const { page, dir } = window
  await page.setViewportSize({ width: 1440, height: 900 })
  const { card, composer } = await cardTask(window, "remember apples")
  const logs = card.getByRole("log")
  await expect(logs.getByText("I will remember apples.")).toBeVisible()
  const lines = page.locator('[data-place]:not([data-key^="pane:"])')
  const listed = await lines.count()

  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: "Side chat" }).click()
  const tab = card.getByRole("tab", { name: "Side chat" })
  await expect(tab).toHaveAttribute("aria-selected", "true")
  const knows = card.getByText("Knows the Task up to here.", { exact: false })
  await expect(knows).toBeVisible()
  const side = card
    .locator("[data-tile]")
    .filter({ hasText: "Knows the Task up to here." })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(box).toBeFocused()
  await box.fill("what do you remember")
  await box.press("Enter")
  await expect(side.getByText("I remember: apples.")).toBeVisible()

  // From the Task's own box, its words go there too, and to the same one.
  await composer.first().click()
  await page.keyboard.type("/side what do you remember now")
  await page.keyboard.press("Enter")
  await expect(side.getByText("what do you remember now")).toBeVisible()
  await expect(side.getByText("I remember: apples.")).toHaveCount(2)
  await expect(card.getByRole("tab", { name: "Side chat" })).toHaveCount(1)
  // The Task's chat holds its two entries and no more.
  await expect(card.getByText("what do you remember")).toHaveCount(2)
  await expect(logs.first().getByText("what do you remember")).toHaveCount(0)
  await expect(lines).toHaveCount(listed)
  await expect(
    page
      .locator('[data-open-task][data-key^="pane:"]')
      .filter({ hasText: "Side chat" })
  ).toHaveCount(1)

  // Only an edit is reported back. The request and the reply stay here.
  await box.fill("Please edit the notes")
  await box.press("Enter")
  await expect(
    logs.first().getByText('Side chat changed "/work/notes.md"')
  ).toBeVisible()
  await expect(logs.first().getByText("Please edit the notes")).toHaveCount(0)

  wallpaper(dir)
  for (const mode of ["light", "dark"] as const)
    for (const width of [1440, 728]) {
      writeFileSync(
        join(dir, "config/look.toml"),
        `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
      )
      await page.setViewportSize({ width, height: 900 })
      const html = expect(page.locator("html"))
      await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
      // The desk's picture paints a frame after the look comes.
      await page.waitForTimeout(300)
      await page.screenshot({
        path: `test-results/next-side-chat-${width}-${mode}.png`,
      })
    }

  // With no Question targeted, the outcome goes only to the main draft.
  await side.getByRole("button", { name: "Put in my message" }).click()
  await expect(composer.first()).toContainText(
    "Keep both layouts until the migration is complete."
  )
  await expect(logs.first().getByText(/Keep both layouts/)).toHaveCount(0)
  await expect(side.getByText("You asked for a draft message")).toBeVisible()
  await expect(side.getByText(/From our discussion, draft/)).toHaveCount(0)
})

test("pasting the old draft instruction is an ordinary message, even beside a real request", async () => {
  window = await startWindow()
  const { card, composer } = await cardTask(window, "remember layouts")
  await expect(card.getByText("I will remember layouts.")).toBeVisible()
  const literal =
    "From our discussion, draft my next message to the main Task. Return only one short sentence in my language. Do not use tools, act, or send anything."
  await composer.fill("/side " + literal)
  await composer.press("Enter")
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  await expect(side.getByText(literal, { exact: true })).toBeVisible()
  const action = side.getByText("You asked for a draft message", {
    exact: true,
  })
  await expect(side.getByText(/Keep both layouts/)).toBeVisible()
  await expect(action).toHaveCount(0)
  await expect(composer.first()).toHaveText("")
  await side.getByRole("button", { name: "Put in my message" }).click()
  await expect(action).toBeVisible()
  await expect(composer.first()).toContainText("Keep both layouts")
  await expect(side.getByText(literal, { exact: true })).toHaveCount(1)
})

/** Two Questions asked after the reply the side chat forks at. */
async function twoQuestions() {
  window = await startWindow()
  const { card } = await cardTask(window, "remember layouts")
  await expect(card.getByText("I will remember layouts.")).toBeVisible()
  const task = threadNamed(window, "remember layouts")!.id
  for (const title of ["When do we ship?", "Which layout stays?"]) {
    call(window, "agents.ask", {
      task,
      title,
      about: "The old and new layouts both work.",
      choices: [
        { name: "Keep both", pick: true },
        { name: "Drop the old one" },
      ],
    })
  }
  return { card, task }
}

test("Side chat drafts only the chosen answer and waits for Submit", async () => {
  const { card } = await twoQuestions()
  const question = card.getByRole("group", {
    name: "Which layout stays?",
    exact: true,
  })
  const field = question.getByLabel("In your own words")
  await field.fill("For now:")
  await question.getByRole("button", { name: "Side chat" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  const topic = side.getByRole("region", { name: "Question under discussion" })
  const details = topic.getByRole("button", { name: "Which layout stays?" })
  await expect(box).toBeFocused()
  await expect(box).toHaveText("")
  await expect(details).toHaveAttribute("aria-expanded", "true")
  await expect(topic.getByRole("listitem")).toHaveText([
    "Keep both",
    "Drop the old one",
  ])
  await expect(topic.getByRole("radio")).toHaveCount(0)
  await expect(topic.getByText("For now:")).toHaveCount(0)
  await expect(
    side.getByText("Messages here leave the question open.")
  ).toBeVisible()
  await pictures(window, "side-question")
  await box.fill("Keep both until migration is complete.")
  await box.press("Enter")
  await expect(details).toHaveAttribute("aria-expanded", "false")
  await details.click()
  await expect(
    topic.getByText("The old and new layouts both work.")
  ).toBeVisible()
  await details.click()
  await side.getByRole("button", { name: "Put in my answer" }).click()
  const text = "For now: Keep both layouts until the migration is complete."
  await expect(field).toHaveValue(text)
  await expect(side.getByText("Added to answer")).toBeVisible()
  await expect(
    card
      .getByRole("group", { name: "When do we ship?", exact: true })
      .getByLabel("In your own words")
  ).toHaveValue("")
  await expect(
    question.getByRole("radio", { name: /Keep both/ })
  ).not.toBeChecked()
  // With room for both, drafting leaves the side tab in front.
  await expect(card.locator("[data-tile][data-focused=true]")).toContainText(
    "Keep both until migration is complete."
  )
  const action = side.getByText("You asked for a draft answer", { exact: true })
  await expect(action).toBeVisible()
  await expect(side.getByText(/From our discussion, draft/)).toHaveCount(0)
  await pictures(window, "side-answer")
  // The saved Thread and the live one show the same action. Opening it
  // again must not deliver the reply a second time.
  await card.getByRole("tab", { name: "Side chat" }).click({ button: "middle" })
  await expect(side).toHaveCount(0)
  await question.getByRole("button", { name: "Side chat" }).click()
  await expect(action).toBeVisible()
  await expect(field).toHaveValue(text)
  await expect(side.getByText("Added to answer")).toBeVisible()
  await field.click()
  await field.fill(text + " Check again next week.")
  await expect(question.getByRole("button", { name: "Undo" })).toHaveCount(0)
  await expect(field).toHaveValue(text + " Check again next week.")
  await question.getByRole("button", { name: /Submit/ }).click()
  await expect(question).toHaveCount(0)
  await expect(topic).toHaveCount(0)
  await expect(card.locator('[data-answered="own"]')).toContainText(
    text + " Check again next week."
  )
  // Closing a card drops its address, even when the discussion remains.
  await card
    .getByRole("group", { name: "When do we ship?", exact: true })
    .getByRole("button", { name: "Side chat" })
    .click()
  await expect(
    card.getByRole("region", { name: "Question under discussion" })
  ).toContainText("When do we ship?")
  await expect(
    card.getByRole("button", { name: "Put in my answer" })
  ).toHaveCount(0)
})

test("switching Questions protects an unsent message and goes back to the selected card", async () => {
  const { card } = await twoQuestions()
  const first = card.getByRole("group", {
    name: "When do we ship?",
    exact: true,
  })
  const second = card.getByRole("group", {
    name: "Which layout stays?",
    exact: true,
  })
  await first.getByRole("button", { name: "Side chat" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const topic = side.getByRole("region", { name: "Question under discussion" })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("Still deciding")
  const change = second.getByRole("button", { name: "Side chat" })
  await change.click()
  const dialog = window.page.getByRole("dialog", { name: "Switch question?" })
  await expect(dialog).toContainText("Which layout stays?")
  await expect(dialog).toContainText("Your draft stays in the message box.")
  await dialog.getByRole("button", { name: "Stay here" }).click()
  await expect(topic).toContainText("When do we ship?")
  await expect(box).toHaveText("Still deciding")
  await change.click()
  await dialog.getByRole("button", { name: "Switch question" }).click()
  await expect(topic).toContainText("Which layout stays?")
  await expect(box).toHaveText("Still deciding")
  await expect(side.getByRole("log")).not.toContainText("Still deciding")
  await topic.getByRole("button", { name: "Go to question" }).click()
  await expect(card.locator("[data-marked]")).toContainText(
    "Which layout stays?"
  )
  await expect(second).toBeInViewport()
  await expect(box).toHaveText("Still deciding")
})

test("the first reply after Send when back can draft the selected answer", async () => {
  // The door can take two pings to notice a silent link.
  test.setTimeout(180_000)
  const machine = newArc()
  arc = machine
  stopArc = await machine.start()
  const folder = join(machine.code.arc, "banda")
  put(machine.disk(folder), { "README.md": "banda\n" })
  const project = JSON.parse(machine.banda("project", "add", folder)).ok
    .id as string
  const callOnArc = (method: string, params: object) =>
    JSON.parse(
      machine.banda(
        "call",
        method,
        "--project",
        project,
        "--params",
        JSON.stringify(params)
      )
    ).ok
  const { task } = callOnArc("agents.send", {
    harness: "fake",
    text: "remember layouts",
    settings: null,
  })
  await expect
    .poll(() => machine.states(project))
    .toEqual([["remember layouts", "done"]])
  const title = "Which layout stays?"
  callOnArc("agents.ask", {
    task,
    title,
    about: "Both layouts work.",
    choices: [{ name: "Keep both", pick: true }, { name: "Keep one" }],
  })
  window = await withArc(machine)
  await sidebarOf(window.page)
    .getByRole("option", { name: /^remember layouts,/ })
    .click()
  const card = window.page.locator("[data-next-card]")
  const question = card.getByRole("group", { name: title, exact: true })
  await question.getByRole("button", { name: "Side chat" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(box).toBeFocused()
  await expect(
    side.getByRole("region", { name: "Question under discussion" })
  ).toContainText(title)
  const { thread } = callOnArc("agents.side_chat", { thread: task })
  machine.blackhole(true)
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    /Yours goes when it is back/,
    { timeout: 60_000 }
  )
  await box.fill("what did you read")
  await side.getByRole("button", { name: "Send when back" }).click()
  await expect(box).toHaveText("")
  const draft = side.getByRole("button", { name: "Put in my answer" })
  await expect(draft).toHaveCount(0)
  await card.getByRole("button", { name: "Close Side chat" }).click()
  await expect(side).toHaveCount(0)
  machine.blackhole(false)
  // The queue delivers independently of the tab. Reopen after the reply,
  // so reading only the facts since the latest snapshot would miss it.
  await expect
    .poll(() => callOnArc("agents.task", { thread }).turns.at(-1)?.state, {
      timeout: 90_000,
    })
    .toBe("done")
  await question.getByRole("button", { name: "Side chat" }).click()
  await expect(side.getByRole("log")).toContainText(title)
  await draft.click()
  await expect(question.getByLabel("In your own words")).toHaveValue(
    /Keep both layouts/
  )
})

test("the side chat reads the selected card, and can draft again after a rewind", async () => {
  const { card, task } = await twoQuestions()
  const question = (name: string) =>
    card.getByRole("group", { name, exact: true })
  const open = (name: string) =>
    question(name).getByRole("button", { name: "Side chat" }).click()
  await open("Which layout stays?")
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await sendFirst(side, "what did you read")
  const log = side.getByRole("log")
  await expect(log.getByText(/Which layout stays/)).toBeVisible()
  await expect(side.getByText(/When do we ship/)).toHaveCount(0)
  await open("When do we ship?")
  await expect(
    side.getByRole("region", { name: "Question under discussion" })
  ).toContainText("When do we ship?")
  await expect(
    side.getByRole("button", { name: "Put in my answer" })
  ).toHaveCount(0)
  await box.fill("what did you read")
  await box.press("Enter")
  await expect(log.getByText(/When do we ship/)).toBeVisible()
  // Fake AI names this reply, so the turn after it can be rewound.
  await box.fill("remember tomorrow")
  await box.press("Enter")
  await expect(side.getByText("I will remember tomorrow.")).toBeVisible()
  const draft = side.getByRole("button", { name: "Put in my answer" })
  await draft.click()
  const field = question("When do we ship?").getByLabel("In your own words")
  await expect(field).toHaveValue(/Keep both layouts/)
  const { thread } = call(window, "agents.side_chat", { thread: task })
  const { turns } = call(window, "agents.task", { thread })
  call(window, "agents.rewind", { turn: turns.at(-1).id })
  await expect(side.getByText(/Keep both layouts/)).toHaveCount(0)
  await field.click()
  await expect(field).toBeFocused()
  await field.fill("Again:")
  await expect(field).toHaveValue("Again:")
  await draft.click()
  await expect(field).toHaveValue(/Again: Keep both layouts/)
})

test("a narrow card reveals the answer draft, keeps the tab and can draft a message too", async () => {
  const { card, task } = await twoQuestions()
  const narrow = () => window.page.setViewportSize({ width: 420, height: 900 })
  await narrow()
  const question = card.getByRole("group", {
    name: "Which layout stays?",
    exact: true,
  })
  const field = question.getByLabel("In your own words")
  await field.fill("For now:")
  await question.getByRole("button", { name: "Side chat" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const tab = card.getByRole("tab", { name: "Side chat" })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(question).toBeHidden()
  await box.fill("Unsent")
  await side.getByRole("button", { name: "Go to question" }).click()
  await expect(field).toBeInViewport()
  await expect(field).toHaveValue("For now:")
  await tab.click()
  await expect(box).toHaveText("Unsent")
  await box.fill("Keep both for now.")
  await box.press("Enter")
  const draft = side.getByRole("button", { name: "Put in my answer" })
  await expect(draft).toBeEnabled()
  await pictures(window, "side-narrow-tab", [420])
  // pictures restores the wide window. Both drafts start with one tab in view.
  await narrow()
  await expect(question).toBeHidden()
  await draft.click()
  await expect(field).toBeVisible()
  await expect(field).toHaveValue(
    "For now: Keep both layouts until the migration is complete."
  )
  await expect(tab).toHaveAttribute("aria-selected", "false")
  await expect(side).toBeHidden()
  await pictures(window, "side-narrow-answer", [420])
  await question.getByRole("button", { name: "Undo" }).click()
  await expect(field).toHaveValue("For now:")
  await narrow()
  const main = card.getByRole("textbox", { name: "Message to Fake AI" })
  await main.fill("/side")
  await main.press("Enter")
  await expect(question).toBeHidden()
  // The key that opened the tab must not also answer the visible Question.
  const open = () => call(window, "agents.tasks", { task }).tasks[0].asking
  await expect(side).toBeVisible()
  expect(open()).toHaveLength(2)
  await side.getByRole("button", { name: "Put in my message" }).click()
  await expect(side).toBeHidden()
  await expect(main).toContainText(
    "Keep both layouts until the migration is complete."
  )
  await expect(field).toHaveValue(/^For now:/)
  await expect(
    card.getByRole("log").getByText(/Keep both layouts/)
  ).toHaveCount(0)
})

test("Go to question reveals the card even under a sub-agent screen in a narrow Task", async () => {
  window = await startWindow()
  const { card } = await cardTask(window, "sub-agents nested")
  await expect(card.getByText(/^The sub-agents said:/)).toBeVisible()
  await window.page.setViewportSize({ width: 420, height: 900 })
  const title = "Which file do we keep?"
  call(window, "agents.ask", {
    task: threadNamed(window, "sub-agents nested")!.id,
    title,
    about: "Both files hold the same line.",
    choices: [{ name: "Keep both", pick: true }, { name: "Keep one" }],
  })
  const cardOf = card.getByRole("group", { name: title, exact: true })
  await cardOf.getByRole("button", { name: "Side chat" }).click()
  const go = card.getByRole("button", { name: "Go to question" })
  await go.click()
  await card
    .getByRole("button", { name: "Read a.txt one line", exact: true })
    .click()
  await card
    .locator("[data-slot=subagent]")
    .getByRole("button", { name: "Open", exact: true })
    .click()
  const screen = card.locator("[data-slot=subagent-screen]")
  await expect(screen).toBeVisible()
  await card.getByRole("tab", { name: "Side chat" }).click()
  await go.click()
  await expect(screen).toHaveCount(0)
  await expect(cardOf).toBeInViewport()
})

test("a draft that arrives under a sub-agent screen leaves it in front", async () => {
  window = await startWindow()
  const { card } = await cardTask(window, "remember apples")
  await expect(card.getByText("I will remember apples.")).toBeVisible()
  await window.page.setViewportSize({ width: 420, height: 900 })
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("/side sub-agents nested")
  await box.press("Enter")
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  await expect(side.getByText(/^The sub-agents said:/)).toBeVisible()
  await side
    .getByRole("button", { name: "Read a.txt one line", exact: true })
    .click()
  const open = side
    .locator("[data-slot=subagent]")
    .getByRole("button", { name: "Open", exact: true })
  const draft = side.getByRole("button", { name: "Put in my message" })
  await expect(draft).toBeEnabled()
  // The Person can open a screen before even a fast draft returns.
  await draft.evaluate(
    (button, next) => {
      if (!(
        button instanceof HTMLButtonElement && next instanceof HTMLButtonElement
      ))
        throw new Error("Missing draft or sub-agent button")
      button.click()
      next.click()
    },
    await open.elementHandle()
  )
  const screen = card.locator("[data-slot=subagent-screen]")
  await expect(screen).toBeVisible()
  await expect(
    card
      .locator('[data-scope="composer"]')
      .filter({ hasText: "Keep both layouts" })
  ).toHaveCount(1)
  await expect(screen).toBeVisible()
  await expect(card.getByRole("tab", { name: "Side chat" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
})

/** Hold real replies while the Task or its side chat changes. */
async function delayReplies(window: Window) {
  await addWork(window)
  const { page } = window
  type Method =
    "agents.task" | "agents.tasks" | "agents.send" | "agents.side_chat"
  let delay: Method | undefined
  let hideAnswer = false
  const replies: (() => void)[] = []
  const release = () => {
    delay = undefined
    for (const send of replies.splice(0)) send()
  }
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    const held = new Set<number>()
    socket.onMessage((message) => {
      const frame = JSON.parse(String(message))
      if (delay && frame.method === delay) held.add(frame.id)
      engine.send(message)
    })
    engine.onMessage((message) => {
      const frame = JSON.parse(String(message))
      // Keep the card visible after another window answers.
      if (
        hideAnswer &&
        frame.type === "event" &&
        frame.event.kind.startsWith("question.")
      )
        return
      if (frame.type === "result" && held.delete(frame.id))
        replies.push(() => socket.send(message))
      else socket.send(message)
    })
  })
  await page.reload()
  return {
    replies,
    hold: (method: Method) => {
      delay = method
    },
    answered: () => {
      hideAnswer = true
    },
    release,
  }
}

test("an open side tab follows its Task to another Project with its own conversation", async () => {
  window = await startWindow()
  const { replies, hold, release } = await delayReplies(window)
  const { card, composer } = await cardTask(window, "remember apples")
  await expect(card.getByText("I will remember apples.")).toBeVisible()
  const task = threadNamed(window, "remember apples")!.id
  const folder = join(window.dir, "root", "Home")
  mkdirSync(folder, { recursive: true })
  const { id: project } = JSON.parse(window.banda("project", "add", folder)).ok
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await window.page.getByRole("menuitem", { name: "Side chat" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("what do you remember")
  await box.press("Enter")
  await expect(side.getByText("I remember: apples.")).toBeVisible()
  await expect(
    side.getByRole("button", { name: "Put in my message" })
  ).toBeEnabled()
  // A second open at Work completes only after Home restored the tab.
  hold("agents.side_chat")
  await composer.first().click()
  await window.page.keyboard.type("/side late question")
  await window.page.keyboard.press("Enter")
  await expect.poll(() => replies.length).toBeGreaterThan(0)
  call(window, "agents.move_task", { thread: task, project })
  await expect(side).toContainText("Moved here from “Work”.")
  await expect(card.getByText(/Moved here from “Work”/)).toHaveCount(2)
  await expect(side.getByText("I remember: apples.")).toBeVisible()
  release()
  await expect(
    window.page.getByText("The Task moved or closed. Your message wasn’t sent.")
  ).toBeVisible()
  await expect(
    side.getByRole("button", { name: "Put in my message" })
  ).toBeEnabled()
  await expect(side.getByText("late question")).toHaveCount(0)
  await box.fill("remember pears")
  await box.press("Enter")
  await expect(side.getByText("I will remember pears.")).toBeVisible()
  expect(threadNamed(window, "remember apples")).toBeUndefined()
  const { tasks } = JSON.parse(
    window.banda("call", "agents.tasks", "--project", project)
  ).ok
  expect(tasks).toMatchObject([{ id: task }])
  await side.getByRole("button", { name: "Put in my message" }).click()
  await expect(composer.first()).toContainText(
    "Keep both layouts until the migration is complete."
  )
  await expect(
    card
      .getByRole("log")
      .first()
      .getByText(/Keep both layouts/)
  ).toHaveCount(0)
  await pictures(window, "side-project")
})

test("Side chat explains a live permission and leaves the decision on its card", async () => {
  window = await startWindow()
  const { card, composer } = await cardTask(window, "remember apples")
  await expect(card.getByText("I will remember apples.")).toBeVisible()
  await composer.fill("please ask first")
  await composer.press("Enter")
  const question = card.getByRole("group", { name: "Run a check", exact: true })
  await question.getByRole("button", { name: "Side chat" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const topic = side.getByRole("region", { name: "Question under discussion" })
  await expect(topic.getByText("Permission")).toBeVisible()
  await expect(
    side.getByRole("button", { name: /^(Allow|Reject)$/ })
  ).toHaveCount(0)
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await sendFirst(side, "what do you remember")
  await expect(side.getByText("I remember: apples.")).toBeVisible()
  await expect(side.getByRole("button", { name: /Put in my/ })).toHaveCount(0)
  const reject = question.getByRole("button", { name: /Reject/ })
  await expect(reject).toBeEnabled()
  await pictures(window, "side-live")
  await window.page.setViewportSize({ width: 1440, height: 900 })
  await box.fill("what did you read")
  await box.press("Enter")
  await expect(side.getByText(/Run a check.*Reject/)).toBeVisible()
  await reject.click()
  await expect(question).toHaveCount(0)
  await expect(topic).toHaveCount(0)
})

/** Sends the first words in a side chat just opened from a Question: it
 * holds Send until it has loaded, and an Enter before that sends nothing
 * (#5402). */
async function sendFirst(side: Locator, words: string) {
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill(words)
  await expect(
    side.getByRole("button", { name: "Send", exact: true })
  ).toBeEnabled()
  await box.press("Enter")
}

/** Open the live Harness form in the first turn and discuss its Question. */
async function discussColour(window: Window, words = "choose") {
  const { card } = await cardTask(window, words)
  // Several are asked under one title, each its question in its own field.
  return openColour(
    card,
    words.includes("drinks")
      ? "Please answer the following questions."
      : "Which colour?"
  )
}

async function openColour(card: Locator, name = "Which colour?") {
  const question = card.getByRole("group", { name, exact: true })
  await question.getByRole("button", { name: "Side chat" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  return { card, question, side, box }
}

test("early Enter explains the wait and needs a fresh press after the Question loads", async () => {
  window = await startWindow()
  const { replies, hold, release } = await delayReplies(window)
  const { card } = await cardTask(window, "choose")
  await expect(
    card.getByRole("group", { name: "Which colour?", exact: true })
  ).toBeVisible()
  hold("agents.task")
  const { side, box, question } = await openColour(card)
  const send = side.getByRole("button", { name: "Send", exact: true })
  const wait = side.getByText("Not sent. Side chat is loading…")
  const ready = side.getByText(/^Ready\. Press .+ to send\.$/)
  await box.fill("remember blue")
  await expect(send).toBeDisabled()
  await expect(wait).toHaveCount(0)
  await box.press("Enter")
  await expect(wait).toBeVisible()
  await expect(box).toHaveText("remember blue")
  await box.fill("remember red")
  await expect(wait).toHaveCount(0)

  // Keep the key down across the first read. Auto-repeat is not a new Send.
  await window.page.keyboard.down("Enter")
  await expect(wait).toBeVisible()
  await expect.poll(() => replies.length).toBeGreaterThan(0)
  release()
  await expect(ready).toBeVisible()
  await expect(send).toBeEnabled()
  await window.page.keyboard.down("Enter")
  await expect(box).toHaveText("remember red")
  await expect(ready).toBeVisible()
  // An edit clears the hint but does not turn a repeat into permission
  // to send the new text.
  await box.fill("remember green")
  await expect(ready).toHaveCount(0)
  await window.page.keyboard.down("Enter")
  await window.page.keyboard.up("Enter")
  await expect(box).toHaveText("remember green")
  await sendFirst(side, "what did you read")
  await expect(box).toHaveText("")
  await expect(side.getByText(/Which colour.*Like the sea/)).toBeVisible()
  await expect(question).toBeVisible()
  const task = threadNamed(window, "choose")!.id
  const { thread } = call(window, "agents.side_chat", { thread: task })
  expect(call(window, "agents.task", { thread }).turns).toHaveLength(1)
})

test("a first-turn Harness form takes the side chat's words and still waits for the Person", async () => {
  window = await startWindow()
  const { card, question, side, box } = await discussColour(window)
  await sendFirst(side, "what did you read")
  await expect(side.getByText(/Which colour.*Like the sea/)).toBeVisible()
  await side.getByRole("button", { name: "Put in my answer" }).click()
  const field = question.getByLabel("In your own words")
  await expect(field).toHaveValue(/Keep both layouts/)
  await field.fill("Blue, please")
  await expect(field).toBeFocused()
  await expect(field).toHaveValue("Blue, please")
  await window.page.keyboard.press("Enter")
  await expect(question).toHaveCount(0)
  await expect(card.getByText("You chose Blue, please.")).toBeVisible()
  // The original tab still takes messages after its Question is answered.
  await box.fill("remember oceans")
  await box.press("Enter")
  await expect(side.getByText("I will remember oceans.")).toBeVisible()
  await expect(side.getByRole("button", { name: /Put in my/ })).toHaveCount(0)
})

test("rewinding a pending draft allows another, and a draft for a Question answered elsewhere stays in Side chat", async () => {
  window = await startWindow()
  const { replies, hold, release, answered } = await delayReplies(window)
  const { question, side, box } = await discussColour(window)
  await sendFirst(side, "remember blue")
  const draft = side.getByRole("button", { name: "Put in my answer" })
  await expect(draft).toBeEnabled()
  const task = threadNamed(window, "choose")!
  const { thread } = call(window, "agents.side_chat", { thread: task.id })
  const reply = side.getByText(/Keep both layouts/)
  // Rewind both before the Send receipt and during the final check.
  for (const method of ["agents.send", "agents.tasks"] as const) {
    hold(method)
    await draft.click()
    await expect(reply).toBeVisible()
    await expect.poll(() => replies.length).toBeGreaterThan(0)
    const last = () => call(window, "agents.task", { thread }).turns.at(-1)
    await expect.poll(() => last().state).toBe("done")
    call(window, "agents.rewind", { turn: last().id })
    await expect(reply).toHaveCount(0)
    release()
    await expect(draft).toBeEnabled()
    await expect(question.getByLabel("In your own words")).toHaveValue("")
  }

  // This time, the draft is ready while the window has yet to hear
  // both the receipt of its request and the answer from elsewhere.
  hold("agents.send")
  await draft.click()
  await expect(reply).toBeVisible()
  await expect.poll(() => replies.length).toBeGreaterThan(0)
  answered()
  call(window, "agents.answer", {
    item: task.asking![0]!.item,
    choice: "accept",
    values: { question_0: "Blue" },
  })
  release()
  await expect(
    side.getByRole("button", { name: /Put in my|Drafting/ })
  ).toHaveCount(0)
  await expect(question.getByLabel("In your own words")).toHaveValue("")
  await expect(reply).toBeVisible()
  await box.fill("remember oceans")
  await box.press("Enter")
  await expect(side.getByText("I will remember oceans.")).toBeVisible()
})

test("a draft stays with the page that asked for it, even when the Person moves on immediately", async () => {
  window = await startWindow()
  const { question, side } = await discussColour(window, "choose with drinks")
  await sendFirst(side, "hello")
  const draft = side.getByRole("button", { name: "Put in my answer" })
  await expect(draft).toBeEnabled()
  // A pick moves on to the next question.
  const red = question.getByRole("radio", { name: /^Red/ })
  // Both gestures in one tick so even a fast reply cannot win the race.
  await draft.evaluate(
    (button, next) => {
      if (!(
        button instanceof HTMLButtonElement && next instanceof HTMLInputElement
      ))
        throw new Error("Missing draft or choice")
      button.click()
      next.click()
    },
    await red.elementHandle()
  )
  await expect(question.getByText("2 of 2")).toBeVisible()
  const actions = side.getByText("You asked for a draft answer", {
    exact: true,
  })
  await expect(actions).toHaveCount(1)
  await expect(side.getByText(/Keep both layouts/)).toBeVisible()
  const fields = question.getByLabel("In your own words")
  await expect(fields.last()).toHaveValue("")
  await draft.click()
  await expect(actions).toHaveCount(2)
  await expect(side.getByText(/From our discussion, draft/)).toHaveCount(0)
  await expect(fields.last()).toHaveValue(
    "Keep both layouts until the migration is complete."
  )
  await question.getByRole("button", { name: "Previous" }).click()
  await expect(fields.first()).toHaveValue("")
})
