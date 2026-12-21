import { existsSync, writeFileSync } from "node:fs"
import { createServer, type Server } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import { draftTask, terminalIn, startWindow, type Window } from "./window"

let window: Window
let site: Server

test.afterEach(async () => {
  await window?.close()
  site?.close()
})

test("Thread web links open in Banda, Ctrl+click externally, including a popped Thread", async () => {
  site = createServer((_, response) => {
    response.end("<title>Link destination</title><h1>Destination</h1>")
  })
  await new Promise<void>((done) => site.listen(0, "127.0.0.1", done))
  const address = `http://127.0.0.1:${(site.address() as AddressInfo).port}/path?q=one#two`
  window = await startWindow()
  const { app, page } = window
  // Record the real desktop route without launching another application.
  await app.evaluate(({ shell }) => {
    const opened: string[] = []
    ;(globalThis as { linkOpens?: string[] }).linkOpens = opened
    shell.openExternal = async (url) => {
      opened.push(url)
    }
  })
  const external = () =>
    app.evaluate(() => (globalThis as { linkOpens?: string[] }).linkOpens)
  const { thread, composer } = await draftTask(window)
  await composer.fill(
    `[Destination](${address})\n\nhttps://github.com/0x1oceanlabs/banda/issues/493?example=long-address-for-display&source=thread#discussion`
  )
  await composer.press("Enter")
  const link = thread
    .locator('[data-slot="markdown"]')
    .getByRole("link", { name: /^Destination/ })
  await expect(link).toHaveAttribute("href", address)
  await page.screenshot({ path: "test-results/thread-web-links.png" })
  await link.click({ modifiers: ["Control"] })
  await expect.poll(external).toEqual([address])
  await expect(page.locator("webview")).toHaveCount(0)
  await link.click()
  await expect(page.locator("webview")).toHaveCount(1)
  await expect
    .poll(() =>
      app.evaluate(({ webContents }) =>
        webContents
          .getAllWebContents()
          .filter((c) => c.getType() === "webview")
          .map((c) => c.getURL())
      )
    )
    .toEqual([address])
  expect(await external()).toEqual([address])
  expect(page.url()).toContain("app://banda")
  await expect(thread).toBeVisible()

  await composer.click()
  const going = app.waitForEvent("window")
  window.banda("act", "pane.pop-out")
  const popped = await going
  await popped.waitForLoadState()
  const poppedLink = popped
    .locator('[data-slot="markdown"]')
    .getByRole("link", { name: /^Destination/ })
  await poppedLink.click({ modifiers: ["Control"] })
  await expect.poll(external).toEqual([address, address])
  await poppedLink.focus()
  await poppedLink.press("Enter")
  // Its browser came along with the Task, and the link opens beside it.
  await expect(popped.locator("webview")).toHaveCount(2)
  // The Task's window has their pages, and Banda's none (#4802).
  await expect(page.locator("webview")).toHaveCount(0)
  expect(await external()).toEqual([address, address])
  expect(popped.url()).toContain("#pane/")
})

test("a terminal's paths open in Files at their line, and Ctrl+click opens them in their app", async () => {
  window = await startWindow()
  const { app, page, dir } = window
  const project = join(dir, "root", "Work")
  const notes = join(project, "notes.txt")
  await app.evaluate(({ shell }) => {
    const opened: string[] = []
    ;(globalThis as { pathOpens?: string[] }).pathOpens = opened
    shell.openPath = async (path) => {
      opened.push(path)
      return ""
    }
  })
  const outside = () =>
    app.evaluate(() => (globalThis as { pathOpens?: string[] }).pathOpens)
  const screen = await terminalIn(window)
  writeFileSync(notes, "Notes\nsecond\nthird\n")
  await screen.click()
  // The path, line and column as a compiler prints them, on the first row.
  await page.keyboard.type("clear; printf './notes.txt:3:1\\n'; : > printed")
  await page.keyboard.press("Enter")
  await expect.poll(() => existsSync(join(project, "printed"))).toBe(true)
  const canvas = screen.locator("canvas").first()
  const box = (await canvas.boundingBox())!
  const on = { x: box.x + 24, y: box.y + 8 }
  await page.mouse.move(on.x, on.y)
  await expect(canvas).toHaveAttribute(
    "title",
    `${notes}\nClick to open in Banda · Ctrl+click to open in its app`
  )

  await page.keyboard.down("Control")
  await page.mouse.click(on.x, on.y)
  await page.keyboard.up("Control")
  await expect.poll(outside).toEqual([notes])
  await expect(page.locator("webview")).toHaveCount(0)

  // A click soon after is a double click, which selects a word.
  await page.waitForTimeout(600)
  await page.mouse.click(on.x, on.y)
  // In Files, at its line (ADR 0073).
  const file = page.getByRole("region", { name: "notes.txt" })
  await expect(file).toBeVisible()
  await expect(file.locator("[data-lit-line]")).toHaveAttribute(
    "data-lit-line",
    "3"
  )
  expect(await outside()).toEqual([notes])
})

test("a reply's note is a click away and back, in its own reply, and says its words on hover", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  const replies = thread.locator("[data-quotable]")
  const filler = Array.from({ length: 40 }, (_, n) => `Filler line ${n}.`)
  for (const [n, [name, more]] of (
    [
      ["first", []],
      ["second", filler],
    ] as const
  ).entries()) {
    await composer.fill(
      [
        `The ${name} reply cites a note[^one].`,
        ...more,
        `[^one]: The ${name} reply's note.`,
      ].join("\n\n")
    )
    await composer.press("Enter")
    await expect(replies).toHaveCount(n + 1)
  }
  const [first, second] = [replies.nth(0), replies.nth(1)]
  const lit = (place: Locator) =>
    place.evaluate((element) => element.getAnimations().length > 0)
  const citation = second.locator("sup a")
  const note = second.locator("section[data-footnotes] li")
  await expect(second.getByRole("heading", { name: "Notes" })).toBeVisible()
  // Watched, the Thread follows the reply that landed whole to its end
  // (ADR 0094, decision 1); the note's way back takes it up to the
  // citation, and it stays there: the Thread stops following its end.
  await expect(note).toBeInViewport()
  await note.getByRole("link").click()
  await expect(citation).toBeInViewport()
  await expect(note).not.toBeInViewport()

  await citation.hover()
  await expect(citation).toHaveAttribute("title", "The second reply's note.")
  await citation.click()
  // Lit once, from the click: read before the scroll there ends.
  expect(await lit(note)).toBe(true)
  expect(await lit(first.locator("section[data-footnotes] li"))).toBe(false)
  await expect(note).toBeInViewport()
  await page.screenshot({ path: "test-results/thread-notes.png" })

  await note.getByRole("link").click()
  await expect(citation).toBeInViewport()
  expect(app.windows()).toHaveLength(1)
  expect(page.url()).toContain("app://banda")
})
