import { expect, test } from "@playwright/test"
import {
  cardTab,
  draftTask,
  nextCard,
  startWindow,
  type Window,
  openWork,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Person fills in the form an Agent asks with", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("choose a colour")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Which colour?" })
  await expect(question.getByText("Like the sea")).toBeVisible()
  // The question's own words are the last of its choices, not a page.
  await expect(question.getByLabel("In your own words")).toBeVisible()
  await expect(question.getByRole("button", { name: "Next" })).toHaveCount(0)
  await page.screenshot({ path: "test-results/8-form.png" })
  // One question of one choice: its pick answers it.
  await question.getByRole("radio", { name: /^Blue/ }).click()
  await expect(thread.getByText("You chose Blue.")).toBeVisible()
  await expect(question).toBeHidden()
  // Answered, it is its line, the choices opening from it, the one taken
  // marked (#3439).
  const lines = (said: string) =>
    thread.locator("[data-answered]", { hasText: "Which colour?" }).filter({
      hasText: said,
    })
  await lines("Blue").getByRole("button").click()
  await expect(lines("Blue").getByText("taken")).toBeVisible()
  // Closed again, it names no other choice.
  await lines("Blue").getByRole("button").click()

  await composer.fill("choose once more")
  await composer.press("Enter")
  const again = thread.getByRole("group", { name: "Which colour?" }).last()
  // The key after the choices goes to the own words, and Enter sends them.
  await again.getByRole("radio", { name: /^Red/ }).focus()
  await page.keyboard.press("3")
  await expect(again.getByLabel("In your own words")).toBeFocused()
  await page.keyboard.type("Green")
  await page.keyboard.press("Enter")
  await expect(thread.getByText("You chose Green.")).toBeVisible()

  await composer.fill("choose with drinks")
  await composer.press("Enter")
  const both = thread.getByRole("group", {
    name: "Please answer the following questions.",
    exact: true,
  })
  const steps = both.getByRole("navigation", { name: "Questions" })
  await expect(steps.getByRole("button")).toHaveText(["1Colour", "2Drinks"])
  // The question is the title: what its Harness says over all says nothing.
  await expect(both.getByText("Which colour?")).toBeVisible()
  await expect(
    both.getByText("Please answer the following questions.")
  ).toHaveCount(0)
  // The first must be answered: with nothing written in its own words,
  // Enter stays there, as Next does (#4069).
  await both.getByRole("radio", { name: /^Red/ }).focus()
  await page.keyboard.press("3")
  await expect(both.getByLabel("In your own words").first()).toBeFocused()
  await page.keyboard.press("Enter")
  await expect(both.getByRole("button", { name: "Next" })).toBeDisabled()
  await expect(steps.getByRole("button", { name: /Colour/ })).toHaveAttribute(
    "aria-current",
    "step"
  )
  // A step goes to its question, and one that must be answered holds the
  // Submit of the last.
  await steps.getByRole("button", { name: /Drinks/ }).click()
  await expect(both.getByText("What to drink?")).toBeVisible()
  await expect(both.getByRole("button", { name: "Submit" })).toBeDisabled()
  await both.getByRole("button", { name: "Previous" }).click()
  // A pick moves on to the next question, and its step is ticked.
  await both.getByRole("radio", { name: /^Red/ }).focus()
  await page.keyboard.press("2")
  await expect(both.getByText("What to drink?")).toBeVisible()
  await expect(steps.getByLabel("Answered")).toBeVisible()
  await both.getByRole("checkbox", { name: "Tea" }).click()
  await both.getByLabel("In your own words").last().fill("Milk")
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/9-questions.png" })
  await both.getByRole("button", { name: "Submit" }).click()
  await expect(
    thread.getByText("You chose Blue. To drink: Tea, Milk.")
  ).toBeVisible()
  await page.screenshot({ path: "test-results/9-answered.png" })

  // What it showed before it asked, and the answer, stay in sight once
  // the turn's work folds (#2361).
  await composer.fill("choose shown")
  await composer.press("Enter")
  const shown = thread.getByRole("group", { name: "Which colour?" }).last()
  await expect(thread.getByText("Two colours:")).toBeVisible()
  await shown.getByRole("radio", { name: /^Red/ }).click()
  await expect(thread.getByText("You chose Red.")).toBeVisible()
  await expect(
    thread.getByRole("button", { name: /^Worked for/ })
  ).toBeVisible()
  await expect(thread.getByText("Two colours:")).toBeVisible()
  await expect(lines("Red")).toBeVisible()

  // What it asks reads as a reply does: code is code, and a file's path
  // a link, in a choice's words too (#2361).
  await composer.fill("choose marked")
  await composer.press("Enter")
  const marked = thread.getByRole("group", { name: "Which colour?" }).last()
  await expect(marked.locator("code", { hasText: "--sea" })).toBeVisible()
  await expect(marked.getByRole("link", { name: /sea\.css/ })).toBeVisible()
  await page.screenshot({ path: "test-results/9-marked.png" })
  await marked.getByRole("radio", { name: /^Red/ }).click()
  await expect(lines("Red")).toHaveCount(2)

  // A choice that says what it looks like shows it beside the choices:
  // a pick is a look, and Submit chooses (#2361).
  await composer.fill("choose previews")
  await composer.press("Enter")
  const previews = thread.getByRole("group", { name: "Which colour?" }).last()
  const red = previews.getByRole("region", { name: "Preview of Red" })
  await expect(red.getByRole("img", { name: "Red" })).toBeVisible()
  // It says whose it is only where the Person is at another answer.
  const whose = red.getByText("Red", { exact: true })
  await expect(whose).toHaveCount(0)
  await previews.getByLabel("In your own words").fill("Green")
  await expect(whose).toBeVisible()
  // The card is as high whichever preview shows: Submit stays put.
  const top = async () =>
    (await previews.getByRole("button", { name: "Submit" }).boundingBox())!.y -
    (await previews.boundingBox())!.y
  await previews.getByRole("radio", { name: /^Red/ }).click()
  const atRed = await top()
  await previews.getByRole("radio", { name: /^Blue/ }).click()
  const blue = previews.getByRole("region", { name: "Preview of Blue" })
  await expect(blue.getByRole("table")).toBeVisible()
  await expect(blue.locator("code", { hasText: "--sea" })).toBeVisible()
  expect(await top()).toBe(atRed)
  await page.screenshot({ path: "test-results/9-previews.png" })
  const chose = thread.getByText("You chose Blue.", { exact: true })
  await expect(chose).toHaveCount(1)
  await previews.getByRole("button", { name: "Submit" }).click()
  await expect(chose).toHaveCount(2)
  // Answered, the line opens what was chosen, as it looked.
  await lines("Blue").last().getByRole("button").click()
  await expect(
    thread.getByRole("region", { name: "Preview of Blue" }).getByRole("table")
  ).toBeVisible()
})

/** A Thread with a turn done, and plan mode on: Shift+Tab switches it, as
 * in T3 Code. */
async function planning() {
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const planMode = thread.getByRole("button", { name: "Plan", exact: true })
  await composer.press("Shift+Tab")
  await expect(planMode).toBeVisible()
  return { thread, composer, planMode }
}

test("a plan waits for the Person to implement it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer, planMode } = await planning()
  await composer.fill("a plan for the notes")
  await composer.press("Enter")
  const proposed = thread.getByRole("group", { name: "Proposed plan" })
  await expect(proposed).toContainText("You said: a plan for the notes")
  const ready = thread.getByRole("group", { name: "Plan ready" })
  await expect(ready).toContainText("You said: a plan for the notes")
  await expect(composer).toHaveAttribute("aria-placeholder", /refine the plan/)
  await page.screenshot({ path: "test-results/7b-plan-ready.png" })

  await ready.getByRole("button", { name: "Implement" }).click()
  await expect(thread.getByText("You said: Implement the plan.")).toBeVisible()
  await expect(planMode).toBeHidden()
  await expect(ready).toBeHidden()
})

test("a proposed plan opens its table as a Pane like a reply (#4915)", async () => {
  window = await startWindow()
  const { thread, composer } = await planning()
  await composer.fill("Places to visit\n\n| City |\n| --- |\n| Porto |")
  await composer.press("Enter")
  const plan = thread.getByRole("group", { name: "Proposed plan" })
  await expect(plan.getByRole("cell", { name: "Porto" })).toBeVisible()
  await plan.getByRole("button", { name: "Open as Pane" }).click()
  await expect(cardTab(window.page, "Table")).toHaveAttribute(
    "aria-selected",
    "true"
  )
  await expect(
    window.page
      .getByRole("table", { name: "table.csv" })
      .getByRole("cell", { name: "Porto" })
  ).toBeVisible()
})

test("a plan Claude Code asks to carry out shows in its card, answered on the composer", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer, planMode } = await planning()

  // The fake agent asks to leave plan mode with its plan, as Claude Code
  // does: the plan is the card, its answers on the composer.
  await composer.fill("propose")
  await composer.press("Enter")
  const proposed = thread.getByRole("group", { name: "Proposed plan" })
  await expect(
    proposed.getByRole("heading", { name: "Tidy the notes" })
  ).toBeVisible()
  await expect(proposed).toContainText("Sort them.")
  await page.screenshot({ path: "test-results/7c-plan-asked.png" })
  await thread
    .getByRole("group", { name: "Approve Plan" })
    .getByRole("button", { name: "Yes, manually approve edits" })
    .click()
  await expect(thread.getByText("The notes are tidy.")).toBeVisible()
  await expect(proposed.locator("[data-answered=chose]")).toContainText(
    "Yes, manually approve edits"
  )
  // The Thread follows the Harness out of plan mode; nothing waits.
  await expect(planMode).toBeHidden()
  await expect(thread.getByRole("group", { name: "Plan ready" })).toBeHidden()
  await expect(
    thread.getByRole("group", { name: "Proposed plan" })
  ).toHaveCount(1)
})

test("a message sent while the Agent asks says no to it", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)

  await composer.fill("please ask first")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Run a check" })
  // The answer the Harness keeps for next time waits under More.
  await expect(question.getByRole("button", { name: "More" })).toBeVisible()
  await expect(composer).toHaveAttribute(
    "aria-placeholder",
    /^Answer above, or write to say no/
  )
  await composer.fill("something else instead")
  await composer.press("Enter")
  await expect(
    thread.getByText("You said: something else instead")
  ).toBeVisible()
  await openWork(thread)
  await expect(thread.getByText("I did not run the check.")).toBeVisible()

  // Under More an answer's number gives it, as on the card.
  await composer.fill("please ask first")
  await composer.press("Enter")
  await question.getByRole("button", { name: "More" }).click()
  const kept = window.page.getByRole("menuitem").first()
  const number = (await kept.textContent())!.trim().at(-1)!
  expect(number).toMatch(/[1-9]/)
  await window.page.keyboard.press(number)
  await expect(question).toBeHidden()
})

test("a Question's keys answer it from the composer: Esc says no, Enter allows", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)

  await composer.fill("please ask first")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Run a check" })
  await expect(question).toBeVisible()
  await composer.press("Escape")
  await expect(question).toBeHidden()
  await openWork(thread)
  await expect(
    thread.locator("[data-answered=declined]", { hasText: "Run a check" })
  ).toBeVisible()

  // Asked again, Enter in the empty composer gives the main answer.
  await composer.fill("please ask first")
  await composer.press("Enter")
  await expect(question).toBeVisible()
  await composer.press("Enter")
  await expect(thread.getByText("The check passed.")).toBeVisible()
  await expect(question).toBeHidden()
})

test("a tool call opens on what it changed and what it printed", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("edit the notes")
  await composer.press("Enter")
  await expect(thread.getByText("I edited notes.md.")).toBeVisible()
  await openWork(thread)
  // In the past tense once done (ADR 0058, decision 4).
  const edit = thread.getByRole("button", { name: /Edited notes\.md/ })
  await expect(edit).toHaveText(/\+2\s*−1/)
  await edit.click()
  const change = thread.locator("[data-slot=diff]")
  await expect(change).toBeVisible()
  await expect(change.locator("[data-kind=removed]")).toHaveText("−two")
  await expect(change.locator("[data-kind=added]")).toHaveText(["+2", "+four"])

  // Changes opens the turn's Diff beside the Thread, at that file.
  const changed = thread.getByRole("region", { name: "Changed files" })
  // A card with a verb (ADR 0058, decision 7).
  await expect(changed).toContainText("Edited 1 file")
  await changed.getByRole("button", { name: /Changes in .*notes\.md/ }).click()
  const card = nextCard(page)
  const diff = card.getByRole("region", { name: "Diff" })
  await expect(thread).toBeInViewport()
  await expect(card.locator("[data-carries]")).toHaveCount(1)
  const scope = diff.getByRole("button", { name: "Scope" })
  await expect(scope).toHaveText("edit the notes")
  await expect(diff.getByText("two", { exact: true })).toBeVisible()
  await page.screenshot({ path: "test-results/10-diff-pane.png" })
  // Its menu offers the Thread's turns that changed files.
  await scope.click()
  await page.getByRole("menuitem", { name: "Turns" }).hover()
  await expect(
    page.getByRole("menuitem", { name: /edit the notes/ })
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await page.keyboard.press("Escape")
  await cardTab(page, "Diff").click({ button: "middle" })

  await composer.fill("run the tests")
  await composer.press("Enter")
  await expect(thread.getByText("The tests passed.")).toBeVisible()
  await openWork(thread)
  await thread.getByRole("button", { name: /Ran the tests/ }).click()
  const printed = thread.locator("[data-slot=console]")
  await expect(printed).toBeVisible()
  await expect(printed).toContainText("test two ... ok")
  // The fold opened above the reply; the console's own end is in view.
  await printed.scrollIntoViewIfNeeded()
  await expect(printed.getByText("Finished.")).toBeInViewport({ ratio: 1 })
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/10-tool-calls.png" })
})

test("an Agent's plan shows its steps, and the context how full it is", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  await composer.fill("work in steps")
  await composer.press("Enter")
  await expect(thread.getByText("All three steps are done.")).toBeVisible()
  const plan = thread.getByRole("region", { name: "Steps" })
  await expect(plan.getByText("3 of 3", { exact: true })).toBeVisible()
  await expect(plan.getByRole("listitem")).toHaveText([
    /Read the notes/,
    /Fix the typo/,
    /Check the result/,
  ])
  // How full the context is shows from half full (ADR 0031).
  const meter = thread.getByRole("meter", { name: "Context used" })
  await expect(meter).toBeHidden()
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/11-plan.png" })
  await composer.fill("later")
  await composer.press("Enter")
  await expect(meter).toHaveAttribute("aria-valuetext", /^75% of the context/)
})
