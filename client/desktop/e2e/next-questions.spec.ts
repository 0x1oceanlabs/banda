/**
 * Questions in the new window (ADR 0199, #3805): each stands in the chat
 * where it was asked and is answered there, and a line over the composer
 * counts them. Its pictures are `next-questions-*.png`, wide and narrow,
 * in the dark and the light.
 */
import { expect, type Locator, test } from "@playwright/test"
import {
  agentRuns,
  call,
  cardTask,
  hold,
  passOf,
  pictures,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** The new window with one Task, its first message `text`. */
async function nextWindow(text: string) {
  window = await startWindow()
  const { card } = await cardTask(window, text)
  const chat = card.locator("[data-slot=message-scroller-viewport]")
  return {
    task: threadNamed(window, text)!.id,
    card,
    chat,
    box: card.getByRole("textbox", { name: "Message to Fake AI" }),
    line: card.getByRole("group", { name: "Questions that wait" }),
    question: (name: string) => card.getByRole("group", { name, exact: true }),
  }
}

/** The Task's Agent asks its Person to decide, by Banda's `ask`. */
const ask = (
  task: string,
  title: string,
  about = "Both are built.\n\n| Way | Costs |\n| --- | --- |\n| A | 2 days |"
) =>
  call(window, "agents.ask", {
    task,
    title,
    about,
    choices: [
      { name: "Keep both", note: "Nothing goes.", pick: true },
      { name: "Drop the old one" },
    ],
  })

/** Scrolls the chat so the Question `card` is above the view, or as far
 * up as the chat goes: the line over the composer shows only while one is
 * out of sight (ADR 0230). Its title alone is not enough: a card taller
 * than the view is in sight by its answers. */
const away = (card: Locator) =>
  card.evaluate((card) => {
    const view = card.closest("[data-slot=message-scroller-viewport]")!
    view.scrollTop +=
      card.getBoundingClientRect().bottom - view.getBoundingClientRect().top
  })

/** Sends a message after the Questions asked so far, long enough that they
 * are above the view, out of sight. */
async function past(card: Locator, box: Locator) {
  await box.fill(`and on\n\n${"A line of it.\n\n".repeat(12)}`)
  await box.press("ControlOrMeta+Enter")
  await expect(card.getByText("You said: and on")).toBeVisible()
}

/** Whether `part` is wholly in the chat's view. */
const inView = (chat: Locator, part: Locator) => async () => {
  const [view, box] = await Promise.all([
    chat.boundingBox(),
    part.boundingBox(),
  ])
  return (
    !!view &&
    !!box &&
    box.y >= view.y - 1 &&
    box.y + box.height <= view.y + view.height + 1
  )
}

test("the full context opens in place without changing a draft or the recommendation", async () => {
  const { task, question } = await nextWindow("hello")
  ask(task, "Which layout stays?")
  const layout = question("Which layout stays?")
  const show = layout.getByRole("button", { name: /Show full context/ })
  await expect(show).toHaveAttribute("aria-expanded", "false")
  await layout.getByRole("radio", { name: /^Drop the old one/ }).click()
  await layout.getByText("Both are built.").click()
  await expect(layout.getByRole("table")).toContainText("2 days")
  await expect(
    layout.getByRole("radio", { name: /Keep both.*Recommended/ })
  ).not.toBeChecked()
  await expect(
    layout.getByRole("radio", { name: /^Drop the old one/ })
  ).toBeChecked()
  const draft = layout.getByLabel("In your own words")
  await draft.fill("Keep the new layout")
  await layout.getByRole("button", { name: "Hide context" }).press("Enter")
  await expect(layout.getByRole("table")).toHaveCount(0)
  await expect(draft).toHaveValue("Keep the new layout")
  await show.press("Space")
  await expect(layout.getByRole("table")).toBeVisible()
  await expect(draft).toHaveValue("Keep the new layout")
})

test("only hidden context needs a disclosure, including a table on its own", async () => {
  const { task, question } = await nextWindow("hello")
  const toggle = (title: string) =>
    question(title).getByRole("button", { name: /Show full context/ })
  ask(task, "When?", "Both are built.")
  await expect(question("When?").getByText("Both are built.")).toBeVisible()
  await expect(toggle("When?")).toHaveCount(0)
  ask(task, "Which?", "Both are built. ".repeat(50))
  await expect(toggle("Which?")).toBeVisible()
  // With the focus on it a number picks nothing and goes nowhere.
  await toggle("Which?").focus()
  for (const key of ["1", "2", "3", "4"]) await window.page.keyboard.press(key)
  await expect(toggle("Which?")).toBeFocused()
  await expect(
    question("Which?").getByRole("radio", { name: /^Keep both/ })
  ).toBeChecked()
  ask(task, "What cost?", "| Way | Costs |\n| --- | --- |\n| A | 2 days |")
  await toggle("What cost?").click()
  await expect(question("What cost?").getByRole("table")).toBeVisible()
})

test("opening long context at the end of the chat keeps its beginning in sight", async () => {
  const { task, question } = await nextWindow("hello")
  await window.page.setViewportSize({ width: 420, height: 840 })
  ask(task, "When?", "Start here.\n\n" + "More to read.\n\n".repeat(60))
  const card = question("When?")
  await card.getByRole("button", { name: /Show full context/ }).click()
  await expect(card.getByText("More to read.").last()).toBeAttached()
  await expect(card.getByText("Start here.")).toBeInViewport()
  // It is closed at its end, and its card is before the Person still.
  const hide = card.getByRole("button", { name: "Hide context" })
  await expect(hide).not.toBeInViewport()
  await hide.scrollIntoViewIfNeeded()
  await hide.click()
  await expect(
    card.getByRole("button", { name: /Show full context/ })
  ).toBeInViewport()
})

test("a question stands in the chat, is answered there by its keys, and the line over the composer goes with it (#3805)", async () => {
  const { card, chat, box, line, question } = await nextWindow("hello")
  await expect(line).toHaveCount(0)
  await box.fill("please ask first")
  await box.press("Enter")
  const run = question("Run a check")
  await expect(chat.getByRole("group", { name: "Run a check" })).toBeVisible()
  await expect(run).toContainText(/Fake AI asks · now/)
  await expect(run).toContainText("Allow Fake AI to run a command?")
  // It is the card, not a line beside it, and nothing docks.
  await expect(run).toHaveCount(1)
  await expect(card.getByText("Waiting for you: Run a check")).toHaveCount(0)
  // In sight, it has no line over the composer (ADR 0230), and Enter in
  // the empty composer answers it.
  await expect(line).toHaveCount(0)
  await expect(run.locator("[data-enter]")).toBeVisible()
  await box.press("Enter")
  await expect(card.getByText("The check passed.")).toBeVisible()
  await expect(run).toHaveCount(0)
  await expect(line).toHaveCount(0)
})

test("Esc closes Quick Look without answering the Question behind it (#4893)", async () => {
  const { chat, box, question } = await nextWindow("report")
  const { page } = window
  await box.fill("Totals\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\nDone.")
  await box.press("Enter")
  const look = chat.getByRole("button", { name: "Quick Look", exact: true })
  await expect(look).toBeVisible()
  await expect
    .poll(() => threadNamed(window, "report")?.latest?.state)
    .toBe("done")
  await box.fill("please ask first")
  await box.press("Enter")
  const run = question("Run a check")
  const hint = run.getByText("Esc", { exact: true })
  await expect(hint).toBeVisible()
  const waiting = () => threadNamed(window, "report")!.asking
  const before = waiting()
  await box.fill("Check the totals")
  const peek = page.locator("[data-peek]")
  // Fit both in the chat. A click that centres the block can clip the
  // Question, which would then take no keys even without Quick Look.
  await look.evaluate((button) =>
    button.scrollIntoView({ block: "start", behavior: "instant" })
  )
  await expect(hint).toBeVisible()
  await look.click()
  await expect(peek.getByRole("table")).toBeVisible()
  await expect(hint).toBeVisible()
  await page.keyboard.down("Escape")
  await expect(peek).toBeHidden()
  await expect(look).toBeFocused()
  // Still the same physical press, even after the preview has gone.
  await page.keyboard.down("Escape")
  await page.keyboard.up("Escape")
  await expect(hint).toBeVisible()
  expect(waiting()).toEqual(before)
  await expect(box).toHaveText("Check the totals")

  // Tab can leave the block while the preview is up.
  await look.press("Space")
  await expect(peek).toBeVisible()
  await box.press("Escape")
  await expect(peek).toBeHidden()
  await expect(hint).toBeVisible()
  expect(waiting()).toEqual(before)
  await box.press("Escape")
  await expect(run).toHaveCount(0)
  await expect(box).toHaveText("Check the totals")
})

test("Esc closes a block in the Question's own words before it can stop a turn (#4893)", async () => {
  const { task, card, question, box } = await nextWindow("wait")
  await expect(card.getByText("Waiting.")).toBeVisible()
  call(window, "agents.ask", {
    task,
    title: "Keep it?",
    about: "A graph.\n\n```mermaid\ngraph TD; A-->B\n```",
    choices: [{ name: "Keep", pick: true }, { name: "Drop" }],
  })
  const keep = question("Keep it?")
  await keep.getByRole("button", { name: /Show full context/ }).click()
  const look = keep.getByRole("button", { name: "Quick Look", exact: true })
  await look.click()
  const peek = window.page.locator("[data-peek]")
  await expect(peek).toBeVisible()
  await window.page.keyboard.press("Escape")
  await expect(peek).toBeHidden()
  await expect(look).toBeFocused()
  await expect(keep.getByRole("button", { name: "Skip" })).toBeVisible()

  await look.press("Space")
  await expect(peek).toBeVisible()
  await box.press("Escape")
  await expect(peek).toBeHidden()
  expect(threadNamed(window, "wait")?.latest?.state).toBe("running")
  await box.press("Escape")
  await expect(card.getByText("Stopped", { exact: true })).toBeVisible()
})

test("no key answers a question out of sight: Enter brings it, and a row of the line goes to its own (#3805)", async () => {
  const { task, card, chat, box, line, question } = await nextWindow("hello")
  ask(task, "Which layout stays?")
  ask(task, "Push it today?")
  const first = question("Which layout stays?")
  const second = question("Push it today?")
  await expect(first).toBeVisible()
  await expect(second).toBeVisible()
  await expect(line).toContainText("2 questions")
  await expect(line).toContainText("Which layout stays?")

  // What is said after them takes them out of sight; they wait on.
  for (const n of [1, 2, 3]) {
    await box.fill(`more ${n}\n\n${"A line of it.\n\n".repeat(12)}`)
    await box.press("ControlOrMeta+Enter")
    await expect(card.getByText(`You said: more ${n}`)).toBeVisible()
  }
  await expect.poll(inView(chat, first)).toBe(false)
  await expect.poll(inView(chat, second)).toBe(false)

  await box.click()
  await box.press("Enter")
  await expect.poll(inView(chat, first)).toBe(true)
  await expect(line).toContainText("2 questions")

  // The line opens to a row for each, and a row goes to its question.
  await line.getByRole("button", { name: /^2 questions/ }).click()
  const menu = window.page.getByRole("menu", { name: "Open questions" })
  await expect(menu.getByRole("menuitem")).toHaveCount(2)
  await menu.getByRole("menuitem", { name: /Push it today\?/ }).click()
  await expect(menu).toBeHidden()
  await expect(chat.locator("[data-marked]")).toContainText("Push it today?")
  await expect.poll(inView(chat, second)).toBe(true)

  // Both in sight, one alone shows the keys: the focused, or the first.
  const keys = (at: Locator) => at.getByText("Esc", { exact: true })
  await second.getByRole("radio").first().focus()
  await expect(keys(second)).toBeVisible()
  await expect(keys(first)).toBeHidden()
  await second.getByRole("button", { name: /^Submit/ }).click()
  await expect(second).toHaveCount(0)
  await expect(first).toHaveCount(1)
})

test("the line navigates without sending a draft or answering on Enter or Escape", async () => {
  const { task, card, line, box, chat, question } = await nextWindow("hello")
  // A view too low for two Questions: one is always out of sight.
  await window.page.setViewportSize({ width: 1024, height: 520 })
  ask(task, "Which layout stays?")
  await expect(question("Which layout stays?")).toBeVisible()
  await past(card, box)
  const trigger = line.getByRole("button")
  const menu = window.page.getByRole("menu", { name: "Open questions" })
  await box.fill("Remember the narrow layout")
  await trigger.press("Enter")
  await expect(chat.locator("[data-marked]")).toContainText(
    "Which layout stays?"
  )
  await expect(menu).toHaveCount(0)
  await expect(box).toHaveText("Remember the narrow layout")

  ask(task, "Push it today?")
  await away(question("Push it today?"))
  await expect(trigger).toContainText("2 questions")
  const before = await box.boundingBox()
  await trigger.press("Enter")
  await expect(menu).toBeVisible()
  await expect(menu.getByRole("menuitem").first()).toContainText("Fake AI")
  expect(await box.boundingBox()).toEqual(before)
  await window.page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  await expect(trigger).toContainText("2 questions")
  await trigger.press("Enter")
  await expect(menu).toBeVisible()
  await window.page.keyboard.press("End")
  await window.page.keyboard.press("Enter")
  await expect(menu).toBeHidden()
  await expect(chat.locator("[data-marked]")).toContainText("Push it today?")
  await expect(box).toHaveText("Remember the narrow layout")

  await question("Push it today?")
    .getByRole("button", { name: /^Submit/ })
    .click()
  await away(question("Which layout stays?"))
  await expect(trigger).toContainText("Which layout stays?")
  await expect(trigger).not.toHaveAttribute("aria-haspopup", "menu")
  await trigger.click()
  await expect(chat.locator("[data-marked]")).toContainText(
    "Which layout stays?"
  )
  await expect(box).toHaveText("Remember the narrow layout")
})

test("a narrow line opens long titles and reaches the last of eight Questions", async () => {
  const { task, line, chat } = await nextWindow("hello")
  await window.page.setViewportSize({ width: 420, height: 720 })
  const title =
    "Which notification settings should apply to Tasks running on another machine?"
  ask(task, title)
  for (let i = 2; i <= 8; i++) ask(task, `Question number ${i}?`)
  const trigger = line.getByRole("button")
  await expect(trigger).toContainText("8 questions")
  await trigger.click()
  const menu = window.page.getByRole("menu", { name: "Open questions" })
  await expect(menu.getByRole("menuitem").first()).toContainText(title)
  const more = menu.getByRole("menuitem", { name: /more$/ })
  await expect(more).toBeVisible()
  const remaining = Number.parseInt(await more.innerText(), 10)
  const next = menu.getByRole("menuitem").nth(8 - remaining)
  await expect(next).not.toBeInViewport()
  await more.click()
  await expect(next).toBeInViewport({ ratio: 1 })
  await menu.getByRole("menuitem", { name: /Question number 8/ }).click()
  await expect(chat.locator("[data-marked]")).toContainText(
    "Question number 8?"
  )
  await expect(trigger).toContainText("8 questions")
})

test("Enter shows a clipped Question that fits before a separate press can answer it (#4499)", async () => {
  const { task, chat, box, question, line } = await nextWindow("hello")
  await window.page.setViewportSize({ width: 728, height: 640 })
  await expect(chat.getByText("You said: hello")).toBeVisible()
  ask(task, "Which reports?")
  ask(task, "When?")
  const reports = question("Which reports?")
  await expect(line).toContainText("2 questions")
  await box.click()
  // Leave the answers filling more than half the view, the title above it.
  const clip = (press: boolean) =>
    box.evaluate((field, press) => {
      const view = field
        .closest("[data-next-card]")!
        .querySelector("[data-slot=message-scroller-viewport]")!
      const card = view.querySelector("[data-ask]")!.getBoundingClientRect()
      view.scrollTop += card.top - view.getBoundingClientRect().top + 72
      if (press)
        field.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "Enter",
            bubbles: true,
            cancelable: true,
          })
        )
    }, press)
  await clip(false)
  await expect.poll(inView(chat, reports)).toBe(false)
  const enter = reports.locator("[data-enter]")
  await expect(enter).toBeHidden()
  const { keyboard } = window.page
  await keyboard.down("Enter")
  await expect.poll(inView(chat, reports)).toBe(true)
  await expect(enter).toBeVisible()
  await keyboard.down("Enter") // Auto-repeat of the same press.
  await keyboard.up("Enter")
  await expect(line).toContainText("2 questions")
  // Scroll and press together, before IntersectionObserver can update
  // the hints. The previous frame's shortcut must not send an answer.
  await clip(true)
  await expect.poll(inView(chat, reports)).toBe(true)
  await expect(enter).toBeVisible()
  await box.press("Enter")
  await expect(reports).toHaveCount(0)
  // The other waits on: in sight as its card, else in the line (#5716).
  await expect(question("When?").or(line).first()).toBeVisible()
})

test("a Question's about and its choice can each open their first table (#4915)", async () => {
  const { task, question, line } = await nextWindow("hello")
  const table = (city: string) => `| City |\n| --- |\n| ${city} |`
  call(window, "agents.ask", {
    task,
    title: "Which city?",
    about: `Last year.\n\n${table("Lima")}`,
    choices: [
      { name: "First", preview: table("Paris"), pick: true },
      { name: "Second", preview: table("Riga") },
    ],
  })
  const card = question("Which city?")
  await card.getByRole("button", { name: /Show full context/ }).click()
  const look = card.getByRole("button", { name: "Quick Look", exact: true })
  await expect(look).toHaveCount(2)
  await look.first().click()
  const peek = window.page.locator("[data-peek]")
  await expect(peek.getByRole("table")).toContainText("Lima")
  await window.page.keyboard.press("ArrowRight")
  await expect(peek.getByRole("table")).toContainText("Paris")
  await window.page.keyboard.press("ArrowLeft")
  await expect(peek.getByRole("table")).toContainText("Lima")
  await peek.getByRole("button", { name: "Close Table" }).click()
  await expect(peek).toBeHidden()
  await expect(line).toContainText("Which city?")
  await expect(card.getByRole("radio", { name: /^First/ })).toBeChecked()
})

test("a Question beside a running turn leaves Esc to Stop until the turn ends (#4499)", async () => {
  const { task, card, box, question } = await nextWindow("wait")
  await expect(card.getByText("Waiting.")).toBeVisible()
  ask(task, "Which reports?")
  const reports = question("Which reports?")
  const skip = reports.getByRole("button", { name: "Skip" })
  await expect(reports.locator("[data-enter]")).toBeVisible()
  await expect(skip.getByText("Esc")).toBeHidden()
  await expect(skip).not.toHaveAttribute("aria-keyshortcuts")
  await box.press("Escape")
  await expect(card.getByText("Stopped", { exact: true })).toBeVisible()
  await expect(skip.getByText("Esc")).toBeVisible()
  await expect(skip).toHaveAttribute("aria-keyshortcuts", "Escape")
})

test("a question far up a chat drawn anew is reached at once: the rows on the way take their room as it goes (#4101)", async () => {
  const { task, card, chat, box, question } = await nextWindow("hello")
  ask(task, "Which layout stays?")
  const asked = question("Which layout stays?")
  await expect(asked).toBeVisible()
  for (const n of [1, 2, 3, 4, 5, 6]) {
    await box.fill(`more ${n}\n\n${"A line of it.\n\n".repeat(20)}`)
    await box.press("ControlOrMeta+Enter")
    await expect(card.getByText(`You said: more ${n}`)).toBeVisible()
  }
  // The card drawn anew, at the chat's end: no row before it was drawn
  // there, so each counts as 10rem until it is.
  await window.page.reload()
  await expect(card.getByText("You said: more 6")).toBeVisible()
  await expect.poll(inView(chat, asked)).toBe(false)

  await box.click()
  await box.press("Enter")
  await expect(chat.locator("[data-marked]")).toContainText(
    "Which layout stays?"
  )
  await expect.poll(inView(chat, asked), { timeout: 4000 }).toBe(true)
  // Once the hold ends, it stays.
  await window.page.waitForTimeout(3200)
  expect(await inView(chat, asked)()).toBe(true)

  // The Person's own wheel right after a go is theirs: it is not taken
  // back to the question.
  const { mouse } = window.page
  await chat.hover()
  await mouse.wheel(0, 20000)
  await expect.poll(inView(chat, asked)).toBe(false)
  await box.click()
  await box.press("Enter")
  await chat.hover()
  await mouse.wheel(0, 20000)
  await expect.poll(inView(chat, asked)).toBe(false)
  await window.page.waitForTimeout(300)
  expect(await inView(chat, asked)()).toBe(false)
})

test("going to a question as a reply lands stays there: the chat is not taken back to its end", async () => {
  const { task, chat, box, line, question } = await nextWindow("hello")
  ask(task, "Which layout stays?")
  // A lone Question is the line's own destination. It stays there
  // while the Person writes the messages that move it out of sight.
  const row = line.getByRole("button", { name: /Which layout stays\?/ })
  const say = async (words: string) => {
    await box.fill(`${words}\n\n${"A line of it.\n\n".repeat(12)}`)
    await box.press("ControlOrMeta+Enter")
  }
  await say("more")
  await expect(chat.getByText("You said: more")).toBeVisible()
  // In the page, as no key of the test's comes in that very frame: once
  // the reply is there and the scroller has placed what came.
  const went = await row.evaluateHandle((to: HTMLElement) => {
    const view = document.querySelector(
      "[data-next-card] [data-slot=message-scroller-viewport]"
    )!
    return {
      done: new Promise<void>((done) => {
        const look = () => {
          if (
            view.hasAttribute("data-autoscrolling") ||
            !view.textContent.includes("You said: last")
          )
            return
          watch.disconnect()
          to.click()
          done()
        }
        const watch = new MutationObserver(look)
        watch.observe(view, {
          attributeFilter: ["data-autoscrolling"],
          childList: true,
          subtree: true,
        })
      }),
    }
  })
  await say("last")
  await went.evaluate(({ done }) => done)
  const there = inView(chat, question("Which layout stays?"))
  await expect.poll(there).toBe(true)
  // The chat follows what still takes its room for two seconds.
  await window.page.waitForTimeout(2200)
  expect(await there()).toBe(true)
})

test("going to a question gets there though the chat's end moves as it sets off", async () => {
  const { task, chat, box, line, question } = await nextWindow("hello")
  ask(task, "Which layout stays?")
  const row = line.getByRole("button", { name: /Which layout stays\?/ })
  await box.fill(`more\n\n${"A line of it.\n\n".repeat(40)}`)
  await box.press("ControlOrMeta+Enter")
  await expect(chat.getByText("You said: more")).toBeVisible()
  await chat.evaluate((view) => (view.scrollTop = view.scrollHeight))
  await expect(row).toBeVisible()
  // In the page: what stands last gets shorter in the first frame, as a
  // reply that ends does, while the scroll has hardly left the chat's
  // end. The scroller then puts the view back at the end, which stops it.
  await row.evaluate(async (to: HTMLElement) => {
    const last = document.createElement("div")
    last.style.cssText = "height: 60px; flex: none"
    document
      .querySelector("[data-next-card] [data-slot=message-scroller-content]")!
      .append(last)
    const frame = () => new Promise(requestAnimationFrame)
    for (let frames = 0; frames < 30; frames++) await frame()
    to.click()
    await frame()
    last.style.height = "0px"
    // And the next reply comes line by line.
    for (let lines = 1; lines <= 20; lines++) {
      for (let frames = 0; frames < 5; frames++) await frame()
      last.style.height = `${lines * 20}px`
    }
  })
  const there = inView(chat, question("Which layout stays?"))
  await expect.poll(there).toBe(true)
  await window.page.waitForTimeout(2200)
  expect(await there()).toBe(true)
})

test("a sub-agent's question stands in the chat beside the Agent's own, each saying who asks (#3805)", async () => {
  const { task, card, line, question } = await nextWindow(
    "sub-agents three asks"
  )
  // A view too low for two Questions: one is always out of sight.
  await window.page.setViewportSize({ width: 1024, height: 520 })
  const reviewer = question("pnpm vitest")
  await expect(reviewer).toContainText(/Reviewer asks · now/)
  // It parts no group: the three stay one.
  await expect(
    card.getByRole("button", { name: /^3 sub-agents/ })
  ).toBeVisible()
  ask(task, "Which layout stays?")
  const own = question("Which layout stays?")
  await expect(own).toContainText(/Fake AI asks · now/)
  await away(own)
  await expect(line).toContainText("2 questions")
  await pictures(window, "next-questions-two")
  await window.page.setViewportSize({ width: 1024, height: 520 })
  await line.getByRole("button", { name: /^2 questions/ }).click()
  const menu = window.page.getByRole("menu", { name: "Open questions" })
  await expect(menu.getByRole("menuitem", { name: /Reviewer/ })).toBeVisible()
  await pictures(window, "next-questions-line-open")
  await window.page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  await reviewer.getByRole("button", { name: /^Yes/ }).click()
  await expect(reviewer).toHaveCount(0)
  await expect(card.getByText(/^The sub-agents said:/)).toBeVisible()
  // Past its turn, it stands on, in no fold.
  await expect(own).toBeVisible()
})

test("an answered question is its line, once: what was asked over what was decided, no message under it, opened by a click (#3439)", async () => {
  const { task, chat, question } = await nextWindow("hello")
  const lines = chat.locator("[data-answered]")
  const line = (asked: string) => lines.filter({ hasText: asked })

  // A choice taken.
  ask(task, "Which layout stays?")
  const layout = question("Which layout stays?")
  await layout.getByRole("radio", { name: /^Drop the old one/ }).click()
  await layout.getByRole("button", { name: /^Submit/ }).click()
  await expect(line("Which layout stays?")).toHaveAttribute(
    "data-answered",
    "chose"
  )
  await expect(line("Which layout stays?")).toContainText("Drop the old one")
  // In the Person's own words.
  ask(task, "What do we call the plan for teams?")
  const name = question("What do we call the plan for teams?")
  await name.getByLabel("In your own words").fill("Crew")
  await name.getByRole("button", { name: /^Submit/ }).click()
  await expect(line("What do we call the plan for teams?")).toContainText(
    "“Crew”"
  )
  // No message of the Person's says the answer again: the line does. The
  // fake Agent says back what it was told, so that was sent.
  await expect(chat.getByText(/^You said: Your Person answered/)).toHaveCount(2)
  await expect(chat.getByText(/^Your Person answered/)).toHaveCount(0)
  // Skipped, by its Esc button.
  ask(task, "Push it today?")
  const push = question("Push it today?")
  await push.getByRole("button", { name: "Skip" }).click()
  await expect(line("Push it today?")).toHaveAttribute(
    "data-answered",
    "skipped"
  )
  await expect(lines).toHaveCount(3)
  // A click opens it in place: the choices, the one taken, the Agent's pick.
  const opened = line("Which layout stays?")
  await opened.getByRole("button").click()
  await expect(opened).toHaveAttribute("data-open", "true")
  await expect(opened.getByText("taken")).toBeVisible()
  await expect(opened.getByText("Recommended")).toBeVisible()
  await expect(opened.getByText("Both are built.")).toBeVisible()
  await expect(opened).toContainText(
    /Fake AI asked at .*; you answered at .*, and Fake AI was told/
  )
  await pictures(window, "next-answered")
})

test("a question on an issue links it on GitHub, and offers to post nothing there (#3445)", async () => {
  const { task, question } = await nextWindow("hello")
  call(window, "agents.ask", {
    task,
    title: "Close it today?",
    about: "Its fix is in the last Stable.",
    on: "https://github.com/o/r/issues/8",
    choices: [{ name: "Close", pick: true }, { name: "Wait" }],
  })
  const card = question("Close it today?")
  // The engine keeps an issue's page as a pull request's, and GitHub leads
  // from it to the issue: so it opens there, and in no Pane.
  const link = card.getByRole("link", { name: "o/r#8" })
  await expect(link).toHaveAttribute("href", "https://github.com/o/r/pull/8")
  await expect(link).toHaveAttribute("target", "_blank")
  await expect(card.getByRole("switch")).toHaveCount(0)
  await pictures(window, "next-questions-on-a-page")
})

test("an Arc's chat draws its answered questions as a Task's does (#3439)", async () => {
  const { task, card, chat, question } = await nextWindow("hello")
  call(window, "agents.make_arc", { task, arc: true })
  await expect(card.locator("header [data-head-mark=arc]")).toHaveAttribute(
    "title",
    "Here"
  )
  const lines = chat.locator("[data-answered]")
  ask(task, "Which layout stays?")
  const nightly = question("Which layout stays?")
  // The Arc asks by its own name, as one writes to it.
  await expect(nightly).toContainText(/hello asks · now/)
  await expect(
    card.getByRole("textbox", { name: "Message to Fake AI" })
  ).toHaveAttribute("aria-placeholder", "Answer above, or write to hello")
  await nightly.getByRole("radio", { name: /^Drop the old one/ }).click()
  await nightly.getByRole("button", { name: /^Submit/ }).click()
  await expect(lines).toHaveCount(1)
  ask(task, "What do we call the plan for teams?")
  const name = question("What do we call the plan for teams?")
  await name.getByLabel("In your own words").fill("Crew")
  await name.getByRole("button", { name: /^Submit/ }).click()
  await expect(lines).toHaveCount(2)
  // What the Person's answer told the Agent came back, and no bubble of
  // theirs says it: the line does.
  const told =
    'Your Person answered "What do we call the plan for teams?" in their own words: Crew'
  await expect(chat.getByText(`You said: ${told}`)).toBeVisible()
  await expect(chat.getByText(told, { exact: true })).toHaveCount(0)
  await lines.first().getByRole("button").click()
  await expect(lines.first().getByText("taken")).toBeVisible()
  await pictures(window, "next-answered-arc")
})

for (const elsewhere of [false, true]) {
  test(`a pointed Question shows the answer given ${elsewhere ? "elsewhere" : "here"} even before its subscription starts (#5643)`, async () => {
    const { task, card, chat, question, line } = await nextWindow("wait")
    await expect(card.getByText("Waiting.")).toBeVisible()
    call(window, "agents.make_arc", { task, arc: true })
    await expect(card.locator("header [data-head-mark=arc]")).toBeVisible()
    const arc = { dir: await passOf(window) }
    call(window, "agents.send", {
      harness: "fake",
      text: "build",
      settings: null,
    })
    await expect
      .poll(() => threadNamed(window, "build")?.latest?.state)
      .toBe("done")
    const other = threadNamed(window, "build")!.id
    ask(other, "Keep both layouts?")
    const item = threadNamed(window, "build")!.asking![0]!.item
    // Keep the chat's subscription but hold the new one the card opens.
    const release = await hold(window.page, "subscribe")
    const point = await agentRuns(
      arc,
      "point",
      "--task",
      other,
      "--entry",
      item
    )
    expect(point.code, point.stderr).toBe(0)
    const form = question("Keep both layouts?")
    await expect(form).toBeVisible()
    if (elsewhere)
      call(window, "agents.answer", {
        item,
        choice: "accept",
        values: { answer: "2" },
      })
    await form.getByRole("button", { name: /^Submit/ }).click()
    await expect(chat.locator("[data-answered]")).toContainText(
      elsewhere ? "Drop the old one" : "Keep both"
    )
    await expect(form).toHaveCount(0)
    await expect(line).toHaveCount(0)
    await expect(chat.getByText("This Question has its answer.")).toHaveCount(0)
    expect(await release()).toBeGreaterThan(0)
  })
}

test("a number in the empty message box marks an answer, and Enter gives it (#5759)", async () => {
  const { task, card, box, question } = await nextWindow("hello")
  ask(task, "Which layout stays?")
  const layout = question("Which layout stays?")
  const keep = layout.getByRole("radio", { name: /^Keep both/ })
  const drop = layout.getByRole("radio", { name: /^Drop the old one/ })
  await expect(keep).toBeChecked()
  await box.press("2")
  await expect(drop).toBeChecked()
  await expect(box).toHaveText("2")
  // A word after it makes it words, and the card is as it was.
  await box.press("x")
  await expect(keep).toBeChecked()
  await box.press("Backspace")
  await expect(drop).toBeChecked()
  await box.press("Backspace")
  await expect(keep).toBeChecked()
  // The number of the own words goes to them, and is not written.
  await box.press("3")
  const own = layout.getByLabel("In your own words")
  await expect(own).toBeFocused()
  await expect(own).toHaveValue("")
  await expect(box).toHaveText("")
  await box.click()
  await box.press("2")
  await expect(drop).toBeChecked()
  await box.press("Enter")
  await expect(layout).toHaveCount(0)
  await expect(box).toHaveText("")
  await expect(
    card.getByRole("button", { name: /^Which layout stays\?.*Drop/ })
  ).toBeVisible()
  await expect(card.getByText("You said: 2")).toHaveCount(0)
})

test("a message that starts with a number is sent, and one written before the Question marks nothing (#5759)", async () => {
  const { task, card, box, question } = await nextWindow("hello")
  await box.press("2")
  ask(task, "Which layout stays?")
  const layout = question("Which layout stays?")
  await expect(layout.getByRole("radio", { name: /^Keep both/ })).toBeChecked()
  await box.pressSequentially(" files are left")
  await box.press("ControlOrMeta+Enter")
  await expect(card.getByText("You said: 2 files are left")).toBeVisible()
})

test("a number marks a permission's answer and allows nothing by itself (#5759)", async () => {
  const { card, box } = await nextWindow("please ask first")
  const asked = card.getByRole("group").filter({
    has: window.page.getByRole("button", { name: /^Allow/ }),
  })
  const allow = asked.getByRole("button", { name: /^Allow/ }).first()
  await expect(allow).toBeVisible()
  const number = await allow.evaluate(
    (button) => /\d/.exec(button.getAttribute("aria-keyshortcuts") ?? "")?.[0]
  )
  await box.press(number ?? "1")
  await expect(box).toHaveText(number ?? "1")
  await expect(allow).toBeVisible()
  await box.press("Enter")
  await expect(allow).toHaveCount(0)
  await expect(box).toHaveText("")
})

test("a press on the answer a number marks gives it (#5759)", async () => {
  const { box, question } = await nextWindow("choose")
  const colour = question("Which colour?")
  const second = colour.getByRole("radio").nth(1)
  await expect(second).not.toBeChecked()
  await box.press("2")
  await expect(second).toBeChecked()
  await second.click()
  await expect(colour).toHaveCount(0)
  await expect(box).toHaveText("")
})

test("a number marks the Question it was written for, and no other once that one is answered elsewhere (#5759)", async () => {
  const { task, box, question } = await nextWindow("hello")
  // Room for both, whole.
  await window.page.setViewportSize({ width: 1200, height: 1300 })
  ask(task, "One?", "Both are built.")
  const item = threadNamed(window, "hello")!.asking![0]!.item
  ask(task, "Two?", "Both are built.")
  const second = (title: string) =>
    question(title).getByRole("radio", { name: /^Drop the old one/ })
  await expect(second("One?")).toBeInViewport()
  await expect(second("Two?")).toBeInViewport()
  // The keys are the first's.
  await box.press("2")
  await expect(second("One?")).toBeChecked()
  await expect(second("Two?")).not.toBeChecked()
  call(window, "agents.answer", {
    item,
    choice: "accept",
    values: { answer: "1" },
  })
  await expect(question("One?")).toHaveCount(0)
  await expect(box).toHaveText("2")
  await expect(second("Two?")).not.toBeChecked()
})

test("with the Question out of sight a number shows it, and is no message (#5759)", async () => {
  const { task, card, chat, box, question } = await nextWindow("hello")
  ask(task, "Which layout stays?")
  const layout = question("Which layout stays?")
  await past(card, box)
  await away(layout)
  await expect(layout).not.toBeInViewport()
  await box.press("2")
  await box.press("Enter")
  await expect(layout).toBeInViewport()
  await expect.poll(inView(chat, layout)).toBe(true)
  // Shown, it is marked by one more Enter, and given by another.
  const drop = layout.getByRole("radio", { name: /^Drop the old one/ })
  await expect(drop).not.toBeChecked()
  await expect(box).toHaveText("2")
  await box.press("Enter")
  await expect(drop).toBeChecked()
  await box.press("Enter")
  await expect(layout).toHaveCount(0)
  await expect(box).toHaveText("")
  await expect(card.getByText("You said: 2")).toHaveCount(0)
})

test("through several questions the numbers go on from the message box (#5759)", async () => {
  const { card, box } = await nextWindow("choose with drinks")
  const pick = (name: string) =>
    card.getByRole(name === "Red" ? "radio" : "checkbox", { name })
  await expect(pick("Red")).toBeVisible()
  await box.press("1")
  await expect(pick("Red")).toBeChecked()
  await box.press("Enter")
  await expect(pick("Coffee")).toBeVisible()
  await expect(box).toBeFocused()
  await expect(box).toHaveText("")
  await window.page.keyboard.press("2")
  await expect(pick("Coffee")).toBeChecked()
  await expect(pick("Tea")).not.toBeChecked()
  // What shows picked stays so as the question is left and come back to.
  await card.getByRole("button", { name: "Previous" }).click()
  await expect(pick("Red")).toBeChecked()
  await card.getByRole("button", { name: "Next" }).click()
  await expect(pick("Coffee")).toBeChecked()
  await card.getByRole("button", { name: /^Submit/ }).click()
  await expect(pick("Coffee")).toHaveCount(0)
})
