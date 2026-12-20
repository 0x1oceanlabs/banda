import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import { cardTask, startWindow, textOf, type Window } from "./window"

// A file dropped from the Person's computer, in the window and in a
// browser at a door, where it has no path on the machine: kept in one
// place, the Project's data, whatever it was dropped on (#4600).

let window: Window
test.afterEach(async () => window?.close())

/** Drops a file `name` that holds `text` on `where`, as one dragged from
 * another app: made in the page, it has no path on any disk. */
async function dropFile(where: Locator, name: string, text: string) {
  await where.evaluate(
    (element, [name, text]) => {
      const data = new DataTransfer()
      data.items.add(new File([text], name))
      const drop = { dataTransfer: data, bubbles: true, cancelable: true }
      element.dispatchEvent(new DragEvent("dragover", drop))
      element.dispatchEvent(new DragEvent("drop", drop))
    },
    [name, text] as const
  )
}

test("a file dropped on a Thread or a terminal is kept in the Project's data: the message names it, the terminal types its path", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card, composer } = await cardTask(window)
  /** Whether `path` is a kept file's, in the Project's data. */
  const kept = (path: string) =>
    path.startsWith(join(dir, "data", "projects")) &&
    /\/files\/[^/]+\/my-notes\.md$/.test(path)

  // On the Thread: named in the message, as `@` names a file.
  await dropFile(card.getByText("You said: hello"), "my notes.md", "# notes")
  const chips = composer.locator("[data-chip=file]")
  await expect(chips).toHaveText(["my-notes.md"])
  const named = (await chips.first().getAttribute("title"))!
  expect(kept(named)).toBe(true)
  expect(readFileSync(named, "utf8")).toBe("# notes")

  // On a terminal: its path on the terminal's machine typed, as a paste.
  const item = page.getByRole("menuitem", { name: "Terminal", exact: true })
  await expect(async () => {
    if (!(await item.isVisible()))
      await card
        .getByRole("button", { name: "Open beside the Agent" })
        .click({ timeout: 2000 })
    await item.click({ timeout: 2000 })
  }).toPass()
  const screen = card.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  // What is typed reaches `cat` at once, with no line's end.
  await page.keyboard.type("stty -icanon; cat > typed.txt")
  await page.keyboard.press("Enter")
  await dropFile(screen, "my notes.md", "# more notes")
  const typed = () => textOf(join(dir, "root", "Work", "typed.txt"))
  await expect.poll(typed).toMatch(/my-notes\.md $/)
  const path = typed().trimEnd()
  expect(kept(path)).toBe(true)
  expect(path).not.toBe(named)
  expect(readFileSync(path, "utf8")).toBe("# more notes")
  await page.keyboard.press("Control+c")
})
