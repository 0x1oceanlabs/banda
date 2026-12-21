// @vitest-environment happy-dom
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { sources } from "../testing/architecture"
import {
  lookedFrom,
  LookButtons,
  lookPlace,
  stepLook,
  takeLooked,
} from "./look-buttons"

afterEach(() => {
  vi.useRealTimers()
  lookedFrom(null)
  document.body.replaceChildren()
})

/** A Pane drawing three blocks and a separate group of two in its draft,
 * and one block of another Pane; and a window that shows what each Quick
 * Look asks for at once, as the window's `peek` does, taking the block
 * that asked (`shown`). What each opened, in order. */
function panes() {
  const opened: string[] = []
  const window = { shown: null as HTMLElement | null }
  const at = document.createElement("div")
  document.body.append(at)
  const block = (name: string) => (
    <LookButtons
      key={name}
      open={(keep) => {
        opened.push(keep ? `keep ${name}` : name)
        if (!keep) window.shown = takeLooked()
      }}
    />
  )
  act(() =>
    createRoot(at).render(
      <>
        <section aria-label="Thread" data-tile="">
          {["image", "table", "diagram"].map(block)}
          <section aria-label="Draft" data-quick-look-group="">
            {["first draft", "second draft"].map(block)}
          </section>
        </section>
        <section aria-label="Other" data-tile="">
          {block("other")}
        </section>
      </>
    )
  )
  const look = (pane: string, at: number) => {
    const button = document.querySelectorAll<HTMLElement>(
      `section[aria-label="${pane}"] [data-quick-look]`
    )[at]!
    button.scrollIntoView = vi.fn()
    return button
  }
  return { opened, look, window }
}

test("← and → step Quick Look through the blocks of the Pane it was opened from, in their order, and stop at its ends", () => {
  const { opened, look, window } = panes()
  // Pressed, it has the focus, which follows the steps.
  look("Thread", 0).focus()
  act(() => look("Thread", 0).click())
  expect(window.shown).toBe(look("Thread", 0))
  expect(lookPlace(window.shown)).toEqual({ at: 1, of: 3 })
  expect(stepLook(window.shown, 1)).toBe(true)
  expect(document.activeElement).toBe(look("Thread", 1))
  expect(lookPlace(window.shown)).toEqual({ at: 2, of: 3 })
  stepLook(window.shown, 1)
  // At the last, the key is still Quick Look's, and nothing opens.
  expect(stepLook(window.shown, 1)).toBe(true)
  stepLook(window.shown, -1)
  expect(opened).toEqual(["image", "table", "diagram", "table"])
})

test("a step opens as the block's own Quick Look does, never as a Pane; Open as Pane leaves no block to step from", () => {
  const { opened, look, window } = panes()
  act(() =>
    document
      .querySelector<HTMLElement>(
        'section[aria-label="Thread"] [aria-label="Open as Pane"]'
      )!
      .click()
  )
  expect(takeLooked()).toBe(null)
  act(() => look("Thread", 0).click())
  stepLook(window.shown, 1)
  expect(opened).toEqual(["keep image", "image", "table"])
})

test("what Quick Look shows by another road has no block to step from, and an ask whose open came to nothing is forgotten", () => {
  const { look } = panes()
  // Files' tree or an Agent: nothing asked.
  expect(takeLooked()).toBe(null)
  expect(stepLook(null, 1)).toBe(false)
  expect(lookPlace(null)).toBe(null)
  // A file gone: the ask is never taken, and goes stale.
  vi.useFakeTimers()
  lookedFrom(look("Thread", 2))
  vi.advanceTimersByTime(11_000)
  expect(takeLooked()).toBe(null)
})

test("an ask is taken once", () => {
  const { look } = panes()
  lookedFrom(look("Thread", 1))
  expect(takeLooked()).toBe(look("Thread", 1))
  expect(takeLooked()).toBe(null)
})

test("a step from a block hidden since goes on to the next one, not the Pane's first", () => {
  const { opened, look, window } = panes()
  act(() => look("Thread", 1).click())
  look("Thread", 1).checkVisibility = () => false
  stepLook(window.shown, 1)
  expect(opened).toEqual(["table", "diagram"])
})

test("a step stays in its Pane: the last block of one does not step to the next Pane's", () => {
  const { opened, look, window } = panes()
  act(() => look("Thread", 2).click())
  expect(stepLook(window.shown, 1)).toBe(true)
  expect(opened).toEqual(["diagram"])
})

test("a group inside a Pane counts and steps only among its own blocks", () => {
  const { opened, look, window } = panes()
  look("Draft", 0).focus()
  act(() => look("Draft", 0).click())
  expect(lookPlace(window.shown)).toEqual({ at: 1, of: 2 })
  expect(stepLook(window.shown, -1)).toBe(true)
  stepLook(window.shown, 1)
  expect(document.activeElement).toBe(look("Draft", 1))
  expect(lookPlace(window.shown)).toEqual({ at: 2, of: 2 })
  stepLook(window.shown, 1)
  stepLook(window.shown, -1)
  expect(opened).toEqual(["first draft", "second draft", "first draft"])
})

test("Quick Look's keys have one owner: the window alone takes the asking block and steps from it, no block listens for them", () => {
  const root = join(import.meta.dirname, "..", "..", "..", "..")
  // Each part's sources: client/<part>/src and apps/<app>/<part>/src.
  const within = (folder: string) =>
    readdirSync(join(root, folder), { withFileTypes: true })
      .filter((entry) => entry.isDirectory())
      .map((entry) => join(folder, entry.name))
  const folders = ["client", ...within("apps")]
    .flatMap(within)
    .map((part) => join(part, "src"))
    .filter((folder) => existsSync(join(root, folder)))
  const callers = folders
    .flatMap((folder) => sources(join(root, folder), { tests: false }))
    .filter((file) =>
      /\b(?:stepLook|takeLooked)\(/.test(readFileSync(file, "utf8"))
    )
    .map((file) => relative(root, file))
    .sort()
  expect(callers).toEqual([
    "client/ui/src/components/look-buttons.tsx",
    "client/web/src/window/Peek.tsx",
    "client/web/src/window/parts.ts",
  ])
})
