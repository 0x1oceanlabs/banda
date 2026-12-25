import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  draftTask,
  startWindow,
  editorCaret,
  type Window,
  sent,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("@ names a file in the Project's folder, picked from a list", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const project = join(dir, "root", "Work")
  mkdirSync(join(project, "src"), { recursive: true })
  writeFileSync(join(project, "src", "main.ts"), "")
  writeFileSync(join(project, "notes.md"), "")

  await composer.fill("look at @mai")
  const files = page.getByRole("listbox", { name: "Files" })
  await expect(files.getByRole("option")).toHaveCount(1)
  await expect(files.getByRole("option")).toContainText("main.ts")
  await expect(files.getByRole("option")).toContainText("src")
  await page.screenshot({ path: "test-results/18d-files.png" })
  await composer.press("Enter")
  // The file is a chip: its name, the path on hover.
  const chip = composer.locator("[data-chip=file]")
  await expect(chip).toHaveText("main.ts")
  await expect(chip).toHaveAttribute("title", "src/main.ts")
  await expect(files).toBeHidden()
  await page.screenshot({ path: "test-results/18e-file-chip.png" })
  // Backspace takes the space, then the chip whole.
  await composer.press("Backspace")
  await composer.press("Backspace")
  await expect(chip).toHaveCount(0)
  await expect(composer).toHaveText("look at")
  // Undo brings it back with what it pointed at, and redo takes it again.
  await composer.press("ControlOrMeta+z")
  await expect(chip).toHaveAttribute("title", "src/main.ts")
  await composer.press("ControlOrMeta+Shift+z")
  await expect(chip).toHaveCount(0)
  await expect(composer).toHaveText("look at")
  await composer.pressSequentially(" @mai")
  await expect(files.getByRole("option")).toHaveCount(1)
  await composer.press("Enter")
  await composer.pressSequentially("please")
  await composer.press("Enter")
  // It is sent as what it writes.
  await expect(
    thread.getByText("You said: look at @src/main.ts please")
  ).toBeVisible()

  // Nothing that holds the words says so.
  await composer.fill("@nothing-like-it")
  await expect(page.getByText("No file holds that.")).toBeVisible()
})

test("markdown is styled as it is typed, and sent as it was written", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)

  // A pair of delimiters styles what is between them as it closes.
  await composer.pressSequentially("make **this** bold, `npm i` code and ")
  await expect(composer.locator("strong")).toHaveText("this")
  await expect(composer.locator("code")).toHaveText("npm i")
  // Mod+B writes bold from here on, until it is pressed again; a name with
  // _ in it stays as it is.
  await composer.pressSequentially("snake_case_name ")
  await composer.press("ControlOrMeta+b")
  await composer.pressSequentially("this too")
  await composer.press("ControlOrMeta+b")
  await composer.pressSequentially("!")
  await expect(composer.locator("strong")).toHaveText(["this", "this too"])
  await page.screenshot({ path: "test-results/18f-markdown.png" })
  // It is sent as the markdown it was written as.
  await composer.press("Enter")
  await expect
    .poll(sent(window, thread, "snake_case_name"))
    .toBe("make **this** bold, `npm i` code and snake_case_name **this too**!")
  // Its bubble shows it as the box did.
  const bubble = thread.locator("[data-slot=bubble]")
  await expect(bubble.locator("strong")).toHaveText(["this", "this too"])

  // Walked back to, it is styled again.
  await composer.press("ArrowUp")
  await expect(composer.locator("strong")).toHaveText(["this", "this too"])
  await expect(composer.locator("code")).toHaveText("npm i")
})

test("a line's start makes it a heading, a list, a task, a quote or a rule", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const items = composer.locator("[data-item]")
  // At a Person's pace, each key held 20 ms, so they come that far apart:
  // keys sent back to back outrun the editor's news of the selection, and
  // a line's start reads text it has not heard of (issue #728).
  const typing = { delay: 20 }

  await composer.pressSequentially("# Plan", typing)
  await expect(composer.locator("h1")).toHaveText("Plan")
  // After a heading comes text; a list goes on with Shift+Enter, and an
  // empty item ends it, the line text again.
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("- one", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("two", typing)
  await expect(items).toHaveText(["•one", "•two"])
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  // Numbers go on; Tab takes an item in.
  await composer.pressSequentially("1. first", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("second", typing)
  await expect(items.nth(3)).toHaveText("2.second")
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  // A task's box ticks with a click.
  await composer.pressSequentially("- [ ] ship it", typing)
  const box = composer.getByRole("checkbox", { name: "To do" })
  await box.click()
  await expect(composer.getByRole("checkbox", { name: "Done" })).toBeChecked()
  await composer.press("End", typing)
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("> said so", typing)
  await expect(composer.locator("blockquote")).toHaveText("said so")
  await composer.press("Shift+Enter", typing)
  await composer.press("Shift+Enter", typing)
  await composer.pressSequentially("---", typing)
  await expect(composer.locator("hr")).toHaveCount(1)
  await composer.pressSequentially("end", typing)
  await page.screenshot({ path: "test-results/18g-blocks.png" })

  // It is sent as the markdown it was written as.
  await composer.press("Enter", typing)
  const written = [
    "# Plan",
    "- one",
    "- two",
    "1. first",
    "2. second",
    "- [x] ship it",
    "> said so",
    "---",
    "end",
  ].join("\n")
  await expect.poll(sent(window, thread, "ship it")).toBe(written)

  // Backspace at an item's start makes it text again. Back in the box by
  // a click, as a Person comes back from a message's Copy: the focus given
  // back alone leaves the page's caret where it was.
  await composer.click()
  await composer.pressSequentially("- gone", typing)
  await composer.press("Home", typing)
  // Keys outrun the selection's news to the editor, by more than a turn
  // on a slow machine: wait till the editor has the caret at the line's
  // start (issue #728).
  await expect.poll(() => editorCaret(composer)).toBe(0)
  await composer.press("Backspace", typing)
  await expect(items).toHaveCount(0)
  await expect(composer.locator("p")).toHaveText("gone")
})

test("``` and Enter starts code: coloured, its language picked, left by its fence", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const block = composer.locator("[data-code]")

  await composer.pressSequentially("```ts")
  await composer.press("Enter")
  await expect(block).toHaveCount(1)
  const language = composer.getByRole("combobox", { name: "Language" })
  await expect(language).toHaveValue("typescript")
  // In code, Enter starts a line as far in as the one before; Shift+Tab
  // moves it out.
  await composer.pressSequentially("if (a) {")
  await composer.press("Enter")
  await composer.pressSequentially("  go()")
  await composer.press("Enter")
  await composer.pressSequentially("}")
  await composer.press("Shift+Tab")
  // Shiki colours it.
  await expect(block.locator("span[style*='--sdm-c']").first()).toBeVisible()
  // Enter after the closing fence leaves the code.
  await composer.press("Enter")
  await composer.pressSequentially("```")
  await composer.press("Enter")
  await composer.pressSequentially("done")
  await language.selectOption("python")
  await page.screenshot({ path: "test-results/18h-code.png" })

  await composer.getByText("done").click()
  await composer.press("End")
  await composer.press("Enter")
  const written = "```python\nif (a) {\n  go()\n}\n```\ndone"
  await expect.poll(sent(window, thread, "go()")).toBe(written)
})

test("typed over chosen text, * styles it and ( goes round it; Shift+Tab takes an item out, then is plan mode's", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const project = join(dir, "root", "Work", "src")
  mkdirSync(project, { recursive: true })
  writeFileSync(join(project, "main.ts"), "")
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  // Keys outrun the selection's news to the editor; let it arrive (issue
  // #728).
  const settle = () =>
    page.evaluate(() => new Promise((done) => setTimeout(done)))
  const choose = async (
    start: "Home" | "End",
    move: number,
    length: number
  ) => {
    await composer.press(start)
    const away = start === "Home" ? "ArrowRight" : "ArrowLeft"
    for (let at = 0; at < move; at += 1) await composer.press(away)
    for (let at = 0; at < length; at += 1) await composer.press(`Shift+${away}`)
    await settle()
  }

  await composer.pressSequentially("say word now")
  await choose("Home", 4, 4)
  await composer.press("*")
  await expect(composer.locator("em")).toHaveText("word")
  // Again, and it is bold.
  await composer.press("*")
  await expect(composer.locator("strong")).toHaveText("word")
  await expect(composer.locator("em")).toHaveCount(0)
  await choose("End", 0, 3)
  await composer.press("(")
  await expect(composer.locator("p")).toHaveText("say word (now)")

  // In a list, Shift+Tab takes an item out; at the start, it is plan
  // mode's, as everywhere else.
  await composer.press("End")
  await settle()
  await composer.press("Shift+Enter")
  await composer.pressSequentially("- item")
  const item = composer.locator("[data-item]")
  await composer.press("Tab")
  await expect(item).toHaveCSS("padding-inline-start", /^[1-9]/)
  await composer.press("Shift+Tab")
  await expect(item).toHaveCSS("padding-inline-start", "0px")
  const planMode = thread.getByRole("button", { name: "Plan", exact: true })
  await expect(planMode).toBeHidden()
  await composer.press("Shift+Tab")
  await expect(planMode).toBeVisible()
  // With a file's name being typed, Tab picks it, as the list says.
  await composer.pressSequentially(" @mai")
  const files = page.getByRole("listbox", { name: "Files" })
  await expect(files.getByRole("option")).toHaveCount(1)
  await composer.press("Tab")
  await expect(composer.locator("[data-chip=file]")).toHaveText("main.ts")
  await expect(item).toHaveCSS("padding-inline-start", "0px")
  await page.screenshot({ path: "test-results/18i-wrap.png" })

  await composer.press("Enter")
  const said = thread.locator("[data-slot=bubble]").filter({ hasText: "item" })
  // Sent, it shows as the box did: the style, the item and the chip.
  await expect(said.locator("strong")).toHaveText("word")
  await expect(said).toContainText("say word (now)•item")
  await expect(said.locator("[data-chip=file]")).toHaveText("main.ts")
  await expect(said.locator("[data-chip=file]")).toHaveAttribute(
    "title",
    "src/main.ts"
  )
})

test("the box behaves: words typed or pasted in the Thread reach it, a long message waits, an IME's Enter is its own", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await expect(composer).toHaveAttribute(
    "aria-placeholder",
    /^Write to Fake AI\. @ files, \/ commands$/
  )
  await composer.fill("hello")
  await composer.press("Enter")
  const said = thread.getByText("You said: hello")
  await expect(said).toBeVisible()

  // A key typed after a click in the Thread goes into the box, and so
  // does text pasted there.
  await said.click()
  await expect(composer).not.toBeFocused()
  await page.keyboard.type("more")
  await expect(composer).toBeFocused()
  await expect(composer).toHaveText("more")
  await said.click()
  await page.evaluate(() => {
    const data = new DataTransfer()
    data.setData("text/plain", " words")
    const paste = { clipboardData: data, bubbles: true, cancelable: true }
    document.activeElement?.dispatchEvent(new ClipboardEvent("paste", paste))
  })
  await expect(composer).toHaveText("more words")

  // Enter while an IME composes is the IME's.
  await composer.evaluate((field) =>
    field.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Enter",
        isComposing: true,
        bubbles: true,
        cancelable: true,
      })
    )
  )
  await expect(composer).toHaveText("more words")

  // A message longer than a Harness takes says so, and is not sent.
  await composer.fill("x".repeat(120_001))
  const long = page.getByRole("alert").filter({ hasText: "limit" })
  await expect(long).toHaveText(
    "The message is 1 character over the 120,000-character limit. Shorten or split it before sending."
  )
  await expect(thread.getByRole("button", { name: "Send" })).toBeDisabled()
  await composer.press("End")
  await composer.press("Backspace")
  await expect(long).toBeHidden()
  await composer.fill("more words")
  await composer.press("Enter")
  await expect(thread.getByText("You said: more words")).toBeVisible()
})

test("a file dropped is kept and named in the message, a long paste is a file, and Mod+Shift+V pastes it as text", async () => {
  window = await startWindow()
  const { app, dir } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  const said = thread.getByText("You said: hello")
  await expect(said).toBeVisible()

  // A file dropped on the Thread is kept in the Project and named, as `@`
  // names a file.
  await said.evaluate((where) => {
    const data = new DataTransfer()
    data.items.add(
      new File(["# notes"], "my notes.md", { type: "text/markdown" })
    )
    const drop = { dataTransfer: data, bubbles: true, cancelable: true }
    where.dispatchEvent(new DragEvent("dragover", drop))
    where.dispatchEvent(new DragEvent("drop", drop))
  })
  const chips = composer.locator("[data-chip=file]")
  await expect(chips).toHaveText(["my-notes.md"])
  const path = await chips.first().getAttribute("title")
  // In the Project's data, not its folder (ADR 0026).
  expect(path!.startsWith(join(dir, "data", "projects"))).toBe(true)
  expect(path).toMatch(/\/files\/[^/]+\/my-notes\.md$/)
  expect(readFileSync(path!, "utf8")).toBe("# notes")

  // A text of 32 KiB or more pasted is kept as a file; Mod+Shift+V
  // pastes it as text.
  const long = "word ".repeat(7000)
  await app.evaluate(({ clipboard }, text) => clipboard.writeText(text), long)
  await composer.press("ControlOrMeta+v")
  await expect(chips).toHaveText(["my-notes.md", "pasted-text-1.txt"])
  const pasted = await chips.nth(1).getAttribute("title")
  expect(readFileSync(pasted!, "utf8")).toBe(long)
  await composer.press("ControlOrMeta+Shift+v")
  await expect
    .poll(async () => (await composer.textContent())?.length ?? 0)
    .toBeGreaterThan(long.length - 10)
  await expect(chips).toHaveCount(2)
  // The next is named on from those the message names.
  await composer.press("ControlOrMeta+v")
  await expect(chips.nth(2)).toHaveText("pasted-text-2.txt")
})
