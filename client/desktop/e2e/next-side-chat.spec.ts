/**
 * A Task's side chat in the new window (ADR 0209, #4912): opened from the
 * card's + and by `/side`, it is a tab of its Task's card whose Agent
 * knows the Task, and the Task hears none of it. Its pictures are
 * `next-side-chat-*.png`.
 */
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  call,
  pictures,
  threadNamed,
  cardTask,
  GLASS,
  startWindow,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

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
    logs.first().getByText('Side chat changed "/work/notes.md".')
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

test("Talk it over drafts only the chosen answer and waits for Submit", async () => {
  const { card } = await twoQuestions()
  const question = card.getByRole("group", {
    name: "Which layout stays?",
    exact: true,
  })
  const field = question.getByLabel("In your own words")
  await field.fill("For now:")
  await question.getByRole("button", { name: "Talk it over" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("Keep both until migration is complete.")
  await box.press("Enter")
  await side.getByRole("button", { name: "Put in my answer" }).click()
  const text = "For now: Keep both layouts until the migration is complete."
  await expect(field).toHaveValue(text)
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
  await pictures(window, "side-answer")
  await field.click()
  await field.fill(text + " Check again next week.")
  await expect(field).toHaveValue(text + " Check again next week.")
  await question.getByRole("button", { name: /Submit/ }).click()
  await expect(question).toHaveCount(0)
  await expect(card.locator('[data-answered="own"]')).toContainText(
    text + " Check again next week."
  )
})

test("the side chat reads the selected card, and can draft again after a rewind", async () => {
  const { card, task } = await twoQuestions()
  const question = (name: string) =>
    card.getByRole("group", { name, exact: true })
  const open = (name: string) =>
    question(name).getByRole("button", { name: "Talk it over" }).click()
  await open("Which layout stays?")
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("what did you read")
  await box.press("Enter")
  await expect(side.getByText(/Which layout stays/)).toBeVisible()
  await expect(side.getByText(/When do we ship/)).toHaveCount(0)
  await open("When do we ship?")
  await box.fill("what did you read")
  await box.press("Enter")
  await expect(side.getByText(/When do we ship/)).toBeVisible()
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
  const { card } = await twoQuestions()
  const narrow = () => window.page.setViewportSize({ width: 420, height: 900 })
  await narrow()
  const question = card.getByRole("group", {
    name: "Which layout stays?",
    exact: true,
  })
  const field = question.getByLabel("In your own words")
  await field.fill("For now:")
  await question.getByRole("button", { name: "Talk it over" }).click()
  const side = card.getByRole("region", { name: "Side chat", exact: true })
  const tab = card.getByRole("tab", { name: "Side chat" })
  const box = side.getByRole("textbox", { name: "Message to Fake AI" })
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
  await narrow()
  const main = card.getByRole("textbox", { name: "Message to Fake AI" })
  await main.fill("/side")
  await main.press("Enter")
  await expect(question).toBeHidden()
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

test("an open side tab follows its Task to another Project with its own conversation", async () => {
  window = await startWindow()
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
  call(window, "agents.move_task", { thread: task, project })
  await expect(side).toContainText("Moved here from “Work”.")
  await expect(card.getByText(/Moved here from “Work”/)).toHaveCount(2)
  await expect(side.getByText("I remember: apples.")).toBeVisible()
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
