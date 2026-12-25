import { resolve } from "node:path"
import { expect, test } from "@playwright/test"
import { draftTask, startWindow, type Window, openWork } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a message starts with a slash command its Agent offers", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const commands = thread.getByRole("listbox", { name: "Slash commands" })

  // Its Harness says its slash commands once its session opens.
  await composer.fill("/")
  await expect(
    thread.getByText("No slash commands from Fake AI yet.")
  ).toHaveAttribute("role", "status")
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  await composer.fill("/re")
  await expect(commands.getByRole("option")).toHaveText([
    /^\/review/,
    /^\/plan/,
  ])
  await expect(composer).toHaveAttribute(
    "aria-activedescendant",
    (await commands.getByRole("option").first().getAttribute("id"))!
  )
  await page.screenshot({ path: "test-results/12-commands.png" })
  await composer.press("Enter")
  // Picked, it is a chip, as a file is, and goes as its words.
  const command = composer.locator('[data-chip="command"]')
  await expect(command).toHaveText("review")
  await expect(command).toHaveAttribute("title", "review")
  await expect(commands).toBeHidden()
  await composer.pressSequentially("the notes")
  await composer.press("Enter")
  await expect(thread.getByText("You said: /review the notes")).toBeVisible()
  // Sent, its bubble shows the chip the box did.
  await expect(
    thread.locator('[data-slot=prompt-view] [data-chip="command"]')
  ).toHaveText("review")

  // A slip is dotted under once the caret leaves it, and says which.
  await composer.fill("/reveiw it")
  const slip = composer.locator("[title*='is not a command here']")
  await expect(slip).toHaveText("/reveiw")
  await expect(slip).toHaveAttribute("title", /Like \/review\?$/)
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")

  // The window's own switch plan mode and send nothing.
  await composer.fill("/pl")
  await commands.getByRole("option", { name: /^\/plan/ }).click()
  await expect(composer).toHaveText("")
  await expect(
    thread.getByRole("button", { name: "Plan", exact: true })
  ).toBeVisible()
  await expect(composer).toBeFocused()

  await composer.fill("/default")
  await expect(commands).toBeVisible()
  await composer.press("Escape")
  await expect(commands).toBeHidden()
  await composer.press("Enter")
  await expect(composer).toHaveText("")
  await expect(
    thread.getByRole("button", { name: "Plan", exact: true })
  ).toBeHidden()
  await expect(thread.getByText("You said: /default")).toBeHidden()

  // A command starts any line, not only the message.
  await composer.pressSequentially("first")
  await composer.press("Shift+Enter")
  await composer.pressSequentially("/rev")
  await expect(commands).toBeVisible()
  await composer.press("Enter")
  // Not at the message's start, the Harness reads it as words: no chip.
  await expect(composer.locator("p")).toHaveText(["first", "/review"])
  await expect(composer.locator('[data-chip="command"]')).toHaveCount(0)
})

test("a message names a skill its Agent has with $, anywhere in it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const skills = thread.getByRole("listbox", { name: "Skills" })

  // Before its Harness says its skills, `$` is text, as in a price, and a
  // draft's name of one stays text.
  await composer.pressSequentially("costs $")
  await expect(skills).toBeHidden()
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await expect(composer).toHaveAttribute(
    "aria-placeholder",
    "Write to Fake AI. @ files, / commands, $ skills"
  )

  // Its skills are not slash commands.
  await composer.fill("/")
  await expect(
    thread.getByRole("listbox", { name: "Slash commands" }).getByRole("option")
  ).not.toContainText(["$explain"])

  await composer.fill("")
  await composer.pressSequentially("then $exp")
  await expect(skills.getByRole("option")).toHaveText([/^\$explain/])
  await expect(skills).toContainText("Explain the code it is pointed at")
  await page.screenshot({ path: "test-results/12-skills.png" })
  await composer.press("Enter")
  await expect(skills).toBeHidden()
  const chip = composer.locator('[data-chip="skill"]')
  await expect(chip).toHaveText("explain")
  await composer.pressSequentially("this")
  await composer.press("Enter")
  await expect(thread.getByText("You said: then $explain this")).toBeVisible()
  // Sent, its bubble shows the chip the box did.
  await expect(
    thread.locator('[data-slot=prompt-view] [data-chip="skill"]')
  ).toHaveText("explain")

  // A skill's name pasted is a chip, as a file's path is.
  await composer.evaluate((box) => {
    const data = new DataTransfer()
    data.setData("text/plain", "$explain again")
    const paste = { clipboardData: data, bubbles: true, cancelable: true }
    box.dispatchEvent(new ClipboardEvent("paste", paste))
  })
  await expect(chip).toHaveText("explain")
  await expect(composer).toHaveText("explain again")
})

test("a message carries images to its Agent", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const shot = resolve(import.meta.dirname, "shot.png")
  const files = thread.locator('input[type="file"]')

  // An image goes to the engine as it is added, and can be taken back.
  await files.setInputFiles(shot)
  const waiting = thread.getByRole("list", { name: "Images to send" })
  await expect(waiting.getByRole("img", { name: "shot.png" })).toBeVisible()
  await waiting.getByRole("button", { name: "Remove shot.png" }).click()
  await expect(waiting).toBeHidden()

  // Any other file is kept in the Project and named, as when dropped.
  await files.setInputFiles({
    name: "notes.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("notes"),
  })
  await expect(composer.locator("[data-chip=file]")).toContainText("notes.txt")

  await files.setInputFiles(shot)
  await expect(waiting.getByRole("img", { name: "shot.png" })).toBeVisible()
  await composer.fill("look")
  await page.screenshot({ path: "test-results/13-images-to-send.png" })
  await composer.press("Enter")
  await expect(thread.getByText("You said: look")).toBeVisible()
  await openWork(thread)
  await expect(thread.getByText("I see 1 image: image/png.")).toBeVisible()
  await expect(waiting).toBeHidden()
  const sent = thread.getByRole("button", { name: "Quick Look shot.png" })
  await expect(sent.getByRole("img", { name: "shot.png" })).toBeVisible()
  await page.screenshot({ path: "test-results/14-images.png" })

  // A press shows the image whole, in Quick Look (ADR 0193).
  await sent.click()
  const whole = page.getByRole("region", { name: "Quick Look: shot.png" })
  await expect(whole.getByRole("img")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(whole).toBeHidden()

  // An image added waits in the Thread's draft, as its text does, and
  // comes back with the window. It shows at once, and is the draft's once
  // the engine keeps it: from then on a press looks at it.
  await files.setInputFiles(shot)
  await expect(
    waiting.getByRole("button", { name: "Quick Look shot.png" })
  ).toBeVisible()
  await composer.fill("kept")
  await page.reload()
  await expect(composer).toHaveText("kept")
  await expect(waiting.getByRole("img", { name: "shot.png" })).toBeVisible()

  // An image alone is a message too.
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")
  await expect(composer).toHaveText("")
  await thread.getByRole("button", { name: "Send" }).click()
  await expect(
    thread.getByRole("button", { name: "Quick Look shot.png" })
  ).toHaveCount(2)

  // An image dropped anywhere on the Thread joins the message, and one
  // wider than 2000 pixels goes 2000 wide, as in T3 Code.
  const wide = await page.evaluateHandle(async () => {
    const canvas = new OffscreenCanvas(3000, 1000)
    const context = canvas.getContext("2d")!
    context.fillStyle = "#3b82f6"
    context.fillRect(0, 0, 3000, 1000)
    const blob = await canvas.convertToBlob({ type: "image/png" })
    const dragged = new DataTransfer()
    dragged.items.add(new File([blob], "wide.png", { type: "image/png" }))
    return dragged
  })
  const transcript = thread.getByRole("region", { name: "Task with Fake AI" })
  await transcript.dispatchEvent("dragover", { dataTransfer: wide })
  await transcript.dispatchEvent("drop", { dataTransfer: wide })
  await expect(waiting.getByRole("img", { name: "wide.png" })).toBeVisible()
  await waiting.getByRole("button", { name: "Quick Look wide.png" }).click()
  await expect(
    page.getByRole("region", { name: "Quick Look: wide.png" })
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await composer.fill("wide")
  await composer.press("Enter")
  await expect(thread.getByText("You said: wide")).toBeVisible()
  await thread.getByRole("button", { name: "Quick Look wide.png" }).click()
  const shown = page
    .getByRole("region", { name: "Quick Look: wide.png" })
    .getByRole("img")
  await expect
    .poll(() => shown.evaluate((img: HTMLImageElement) => img.naturalWidth))
    .toBe(2000)
})

test("a message goes into the turn that runs, or waits its turn in the queue", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const waits = thread.getByText("Waiting.")

  // While the Agent works, Enter sends a message into its turn.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(waits).toHaveCount(1)
  await composer.fill("also this")
  // The button steers too, and says so.
  await expect(thread.getByRole("button", { name: "Steer" })).toBeEnabled()
  await page.screenshot({ path: "test-results/15-steer.png" })
  await composer.press("Enter")
  await expect(thread.getByText("Steered: also this.")).toBeVisible()

  // Ctrl+Enter, or Ctrl+click on the button, has it wait for the turn to
  // end.
  await composer.fill("wait again")
  await composer.press("Enter")
  await expect(waits).toHaveCount(2)
  await composer.fill("second")
  await composer.press("Control+Enter")
  await composer.fill("third")
  await thread
    .getByRole("button", { name: "Steer" })
    .click({ modifiers: ["ControlOrMeta"] })
  const queue = thread.getByRole("list", { name: "Waiting messages" })
  await expect(queue.getByRole("listitem")).toHaveCount(2)
  await page.screenshot({ path: "test-results/16-queue.png" })

  const second = queue.getByRole("listitem").filter({ hasText: "second" })
  await second.getByRole("button", { name: "Edit" }).click()
  await second
    .getByRole("textbox", { name: "Waiting message" })
    .fill("second, changed")
  await second.getByRole("button", { name: "Save" }).click()
  await expect(second.getByText("second, changed")).toBeVisible()
  await queue
    .getByRole("listitem")
    .filter({ hasText: "third" })
    .getByRole("button", { name: "Remove" })
    .click()
  await expect(queue.getByRole("listitem")).toHaveCount(1)

  // A stop holds the queue until the Person continues.
  await thread.getByRole("button", { name: "Stop" }).click()
  await expect(
    thread.getByText("One message waits until you continue.")
  ).toBeVisible()
  await page.screenshot({ path: "test-results/17-held.png" })
  await thread.getByRole("button", { name: "Continue" }).click()
  await expect(thread.getByText("You said: second, changed")).toBeVisible()
  await expect(queue).toBeHidden()
  await expect(thread.getByText("third")).toBeHidden()

  // Send now puts a waiting message into the turn that runs.
  await composer.fill("wait once more")
  await composer.press("Enter")
  await expect(waits).toHaveCount(3)
  await composer.fill("now this")
  await composer.press("Control+Enter")
  await queue.getByRole("button", { name: "Send now" }).click()
  await expect(thread.getByText("Steered: now this.")).toBeVisible()
  await expect(queue).toBeHidden()
})

test("a Mac Control-click on Steer queues one message, an ordinary context menu sends nothing", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()

  // Chromium on macOS reports Control-click as a context menu. Exercise
  // that path even on a Linux runner, where Control-click is a click.
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "platform", { value: "MacIntel" })
  })
  await page.reload()
  await composer.fill("after this turn")
  const steer = thread.getByRole("button", { name: "Steer" })
  const queue = thread.getByRole("list", { name: "Waiting messages" })
  await steer.click({ button: "right" })
  await expect(composer).toHaveText("after this turn")
  await expect(queue).toBeHidden()
  await steer.click({ button: "right", modifiers: ["Control"] })
  await expect(queue.getByRole("listitem")).toHaveCount(1)
  await expect(queue).toContainText("after this turn")
  await expect(composer).toHaveText("")

  window.banda("settings", "set", "agents.toml", "enter", "queue")
  await composer.fill("right now")
  const enqueue = thread.getByRole("button", { name: "Queue", exact: true })
  await enqueue.click({ button: "right", modifiers: ["Control"] })
  await expect(thread.getByText("Steered: right now.")).toBeVisible()
})

test("Esc stops the turn that runs and keeps what is written, after a menu's Esc and never a Question's", async () => {
  window = await startWindow()
  const { thread, composer } = await draftTask(window)
  const stopped = thread.getByText("Stopped.", { exact: true })
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()

  // An open menu takes the first Esc; the turn goes on.
  await composer.fill("/")
  const commands = thread.getByRole("listbox", { name: "Slash commands" })
  await expect(commands).toBeVisible()
  await composer.press("Escape")
  await expect(commands).toBeHidden()
  await expect(stopped).toBeHidden()

  // With a message written, Esc stops, and the message stays.
  await composer.fill("keep this")
  await composer.press("Escape")
  await expect(stopped).toBeVisible()
  await expect(composer).toHaveText("keep this")

  // While a Question waits, Esc says no to it and stops nothing.
  await composer.fill("ask")
  await composer.press("Enter")
  const question = thread.getByRole("group", { name: "Run a check" })
  await expect(question).toBeVisible()
  await composer.press("Escape")
  await expect(question).toBeHidden()
  await expect(stopped).toHaveCount(1)
})

test("the composer walks earlier messages, keeps a draft and edits what waits", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await composer.fill("again")
  await composer.press("Enter")
  await expect(thread.getByText("You said: again")).toBeVisible()

  // ↑ and ↓ in an empty box walk what the Person sent.
  await composer.press("ArrowUp")
  await expect(composer).toHaveText("again")
  await composer.press("ArrowUp")
  await expect(composer).toHaveText("hello")
  await composer.press("ArrowDown")
  await composer.press("ArrowDown")
  await expect(composer).toHaveText("")

  // Shift+Enter starts a line; ↑ on the second line moves the caret
  // first, and only then walks the history.
  await composer.pressSequentially("one")
  await composer.press("Shift+Enter")
  await composer.pressSequentially("two")
  await expect(composer.locator("p")).toHaveText(["one", "two"])
  await composer.press("ArrowUp")
  await expect(composer.locator("p")).toHaveText(["one", "two"])
  await composer.press("Enter")
  await expect(thread.getByText(/You said: one\s+two/)).toBeVisible()
  await expect(composer).toHaveText("")

  // Pasted text goes in as plain lines.
  await composer.evaluate((box) => {
    const data = new DataTransfer()
    data.setData("text/plain", "pasted\nlines")
    const paste = { clipboardData: data, bubbles: true, cancelable: true }
    box.dispatchEvent(new ClipboardEvent("paste", paste))
  })
  await expect(composer.locator("p")).toHaveText(["pasted", "lines"])
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")
  await expect(composer).toHaveText("")

  // What is written waits as the Thread's draft, until it is sent.
  const drafts = () =>
    page.evaluate(() =>
      Object.keys(localStorage)
        .filter((key) => key.startsWith("banda.agents.draft."))
        .map((key) => localStorage.getItem(key))
    )
  await composer.fill("half written")
  await expect.poll(drafts).toEqual(["half written"])
  // fill("") can leave the text, the editor's selection behind the page's.
  await composer.press("ControlOrMeta+a")
  await composer.press("Backspace")
  await expect.poll(drafts).toEqual([])

  // ↑ opens the last message that waits, to change it, before the
  // earlier ones.
  await composer.fill("wait here")
  await composer.press("Enter")
  await expect(thread.getByText("Waiting.")).toBeVisible()
  await composer.fill("after it")
  await composer.press("Control+Enter")
  const queue = thread.getByRole("list", { name: "Waiting messages" })
  await expect(queue.getByText("after it")).toBeVisible()
  await expect(composer).toHaveText("")
  await composer.press("ArrowUp")
  const edit = thread.getByRole("textbox", { name: "Waiting message" })
  await expect(edit).toHaveValue("after it")
  await edit.fill("after it, changed")
  await edit.press("Enter")
  await expect(queue.getByText("after it, changed")).toBeVisible()
  await thread.getByRole("button", { name: "Stop" }).click()
})

test("a draft opens with the caret after it, in sight, and its last word opens no suggestions by itself (#3753)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const again = async () => {
    // Started over soon, as after a start that failed, it would ask.
    await page.evaluate(() => localStorage.removeItem("banda.starts"))
    await page.reload()
    await expect(composer).toHaveAttribute("aria-placeholder", /skills$/)
    await composer.focus()
  }

  await composer.fill("then $exp")
  await again()
  const skills = thread.getByRole("listbox", { name: "Skills" })
  await page.waitForTimeout(300)
  await expect(skills).toBeHidden()
  // Typed on, it is the word being typed again.
  await page.keyboard.type("l")
  await expect(composer).toHaveText("then $expl")
  await expect(skills.getByRole("option")).toHaveText([/^\$explain/])

  // After a rule, not in its place.
  await composer.fill("above\n---")
  await again()
  await expect(composer.locator("hr")).toHaveCount(1)
  await page.keyboard.type("below")
  await expect(composer.locator("hr")).toHaveCount(1)
  await expect(composer.locator("p").last()).toHaveText("below")

  const lines = Array.from({ length: 30 }, (_, i) => `line ${i}`)
  await composer.fill(lines.join("\n"))
  await again()
  await expect(composer.getByText("line 29")).toBeInViewport()
  await expect(
    composer.getByText("line 0", { exact: true })
  ).not.toBeInViewport()
})
