import { expect, test } from "@playwright/test"
import { addWork, draftTask, startWindow, type Window, sent } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("text selected in a reply is quoted in the composer, a line apart from what is written after it", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("quote me please")
  await composer.press("Enter")
  const reply = thread.getByText("You said: quote me please")
  await expect(reply).toBeVisible()

  // The button shows once text in one reply is selected.
  const quote = thread.getByRole("button", { name: "Quote", exact: true })
  await expect(quote).toBeHidden()
  await reply.evaluate((element) => {
    const text = element.firstChild!
    const range = document.createRange()
    range.setStart(text, "You said: ".length)
    range.setEnd(text, "You said: quote me".length)
    document.getSelection()!.removeAllRanges()
    document.getSelection()!.addRange(range)
  })
  await expect(quote).toBeVisible()
  await page.screenshot({ path: "test-results/quote-button.png" })
  await quote.click()
  await expect(quote).toBeHidden()
  await expect(composer.locator("blockquote")).toHaveText("quote me")
  await expect(composer).toBeFocused()

  // What is written after it is a paragraph of its own.
  await page.keyboard.type("why?")
  const drafts = () =>
    page.evaluate(() =>
      Object.keys(localStorage)
        .filter((key) => key.startsWith("banda.agents.draft."))
        .map((key) => localStorage.getItem(key))
    )
  await expect.poll(drafts).toEqual(["> quote me\n\nwhy?"])
  await composer.press("Enter")
  // The message goes with its quote as markdown.
  await expect.poll(sent(window, thread, "why?")).toBe("> quote me\n\nwhy?")
})

test("a reply forks its Thread, as in T3 Code: the fork opens in its Pane and names the Thread it came from", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("remember apples")
  await composer.press("Enter")
  const reply = thread.getByText("I will remember apples.")
  await expect(reply).toBeVisible()
  await composer.fill("remember pears")
  await composer.press("Enter")
  await expect(thread.getByText("I will remember pears.")).toBeVisible()

  // The first reply forks at the end of its turn; its button shows by
  // Copy on hover or focus.
  const fork = thread
    .getByRole("button", { name: "Fork from this response" })
    .first()
  await expect(fork).toBeEnabled()
  await fork.focus()
  await page.screenshot({ path: "test-results/fork-button.png" })
  await fork.click()
  const forked = page.getByRole("region", { name: "remember apples fork" })
  await expect(forked.getByText("I will remember apples.")).toBeVisible()
  await expect(forked.getByText("I will remember pears.")).toBeHidden()
  const from = forked.getByRole("button", {
    name: "Forked from remember apples",
  })
  await expect(from).toBeVisible()
  await page.screenshot({ path: "test-results/forked.png" })

  // Its Agent knows only what came before the fork.
  const box = forked.getByRole("textbox")
  await box.fill("what do you remember")
  await box.press("Enter")
  await expect(forked.getByText("I remember: apples.")).toBeVisible()

  // The line opens the Thread it was forked from.
  await from.click()
  const source = page.getByRole("region", {
    name: "remember apples",
    exact: true,
  })
  await expect(source).toHaveAttribute("data-focused", "true")
})

test("Edit from here takes the Thread back to before a message, as in T3 Code, and the message goes back to the composer", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("remember apples")
  await composer.press("Enter")
  await expect(thread.getByText("I will remember apples.")).toBeVisible()
  await composer.fill("remember pears")
  await composer.press("Enter")
  const pears = thread.getByText("I will remember pears.")
  await expect(pears).toBeVisible()

  // The pencil shows by Copy on hover or focus, and asks first.
  const edit = thread.getByRole("button", { name: "Edit from here" }).last()
  // Enabled once its turn ended, then focused: a disabled one takes no
  // focus, and the click finds it hidden (#5133).
  await expect(edit).toBeEnabled()
  await edit.focus()
  await page.screenshot({ path: "test-results/edit-from-here.png" })
  await edit.click()
  const asking = page.getByRole("dialog", { name: "Edit from here?" })
  await expect(asking).toContainText(
    "Files the Agent changed stay as they are."
  )
  await page.screenshot({ path: "test-results/edit-from-here-asks.png" })
  await asking.getByRole("button", { name: "Edit from here" }).click()

  // The message and what came after it leave; its text is in the box.
  await expect(pears).toBeHidden()
  // Only the composer has its text now.
  await expect(thread.getByText("remember pears", { exact: true })).toHaveCount(
    1
  )
  await expect(composer).toHaveText("remember pears")
  await expect(composer).toBeFocused()
  // The sidebar's row no longer says it was the latest message either.
  await expect(page.getByText("remember pears", { exact: true })).toHaveCount(1)

  // The Agent knows only what came before it.
  await composer.press("Control+a")
  await composer.press("Backspace")
  await page.keyboard.type("what do you remember")
  await composer.press("Enter")
  await expect(thread.getByText("I remember: apples.")).toBeVisible()
})

test("an Edit whose answer is lost puts the message back in the composer once the Task went back, and not where it stayed", async () => {
  window = await startWindow()
  const { page } = window
  // Each rewind is answered as one cut off on its way; with `reaches`
  // the engine runs it all the same.
  let reaches = false
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    const cut = new Set<number>()
    socket.onMessage((message) => {
      const { method, id } = JSON.parse(String(message)) as {
        method?: string
        id: number
      }
      const lost = () =>
        socket.send(
          JSON.stringify({
            type: "result",
            id,
            error: { code: "may_have_run", message: "Its answer was lost." },
          })
        )
      if (method !== "agents.rewind") return engine.send(message)
      if (!reaches) return lost()
      cut.add(id)
      engine.send(message)
      lost()
    })
    engine.onMessage((message) => {
      const { type, id } = JSON.parse(String(message)) as {
        type: string
        id?: number
      }
      if (type !== "result" || !cut.has(id!)) socket.send(message)
    })
  })
  await page.reload()
  // The Project is known here before a New Task is asked for: one asked
  // for sooner starts in No Project.
  await addWork(window)
  await page.waitForTimeout(1_000)
  const { thread, composer } = await draftTask(window)
  await composer.fill("remember pears")
  await composer.press("Enter")
  const pears = thread.getByText("I will remember pears.")
  await expect(pears).toBeVisible()
  const edit = async () => {
    const pencil = thread.getByRole("button", { name: "Edit from here" }).last()
    await expect(pencil).toBeEnabled()
    await pencil.focus()
    await pencil.click()
    await page
      .getByRole("dialog", { name: "Edit from here?" })
      .getByRole("button", { name: "Edit from here" })
      .click()
    await expect(thread.getByText("Its answer was lost.")).toBeVisible()
  }

  // It never reached the engine: the message stays in the Task alone.
  await edit()
  await composer.fill("remember plums")
  await composer.press("Enter")
  const plums = thread.getByText("I will remember plums.")
  await expect(plums).toBeVisible()
  await expect(pears).toBeVisible()
  await expect(composer).toHaveText("")

  // It did: the message is in the draft, and the keys stay where they are.
  reaches = true
  await edit()
  await expect(plums).toBeHidden()
  await expect(composer).toHaveText("remember plums")
  await expect(composer).not.toBeFocused()
})
