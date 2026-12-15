// @vitest-environment happy-dom
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { sources } from "../testing/architecture"
import {
  forgetLook,
  isLooked,
  LookButtons,
  settleLook,
  stepLook,
} from "./look-buttons"

afterEach(() => {
  forgetLook()
  document.body.replaceChildren()
})

/** A Pane drawing three blocks, each with its Quick Look and Open as Pane,
 * and one block of another Pane. What each opened, in order. */
function panes() {
  const opened: string[] = []
  const at = document.createElement("div")
  document.body.append(at)
  const block = (name: string) => (
    <LookButtons
      key={name}
      open={(keep) => opened.push(keep ? `keep ${name}` : name)}
    />
  )
  act(() =>
    createRoot(at).render(
      <>
        <section aria-label="Thread" data-tile="">
          {["image", "table", "diagram"].map(block)}
        </section>
        <section aria-label="Other" data-tile="">
          {block("other")}
        </section>
      </>
    )
  )
  const look = (pane: string, at: number) =>
    document.querySelectorAll<HTMLElement>(
      `section[aria-label="${pane}"] [data-quick-look]`
    )[at]!
  return { opened, look }
}

test("← and → step Quick Look through the blocks of the Pane it was opened from, in their order, and stop at its ends", () => {
  const { opened, look } = panes()
  look("Thread", 0).scrollIntoView = vi.fn()
  for (const at of [1, 2]) look("Thread", at).scrollIntoView = vi.fn()
  // Pressed, it has the focus, which follows the steps.
  look("Thread", 0).focus()
  act(() => look("Thread", 0).click())
  expect(stepLook(1)).toBe(true)
  expect(document.activeElement).toBe(look("Thread", 1))
  expect(stepLook(1)).toBe(true)
  // At the last, the key is still Quick Look's, and nothing opens.
  expect(stepLook(1)).toBe(true)
  expect(stepLook(-1)).toBe(true)
  expect(opened).toEqual(["image", "table", "diagram", "table"])
})

test("a step opens as the block's own Quick Look does, never as a Pane", () => {
  const { opened, look } = panes()
  const keep = document.querySelector<HTMLElement>(
    'section[aria-label="Thread"] [aria-label="Open as Pane"]'
  )!
  act(() => keep.click())
  // Open as Pane leaves no Quick Look to step from.
  expect(stepLook(1)).toBe(false)
  look("Thread", 1).scrollIntoView = vi.fn()
  act(() => look("Thread", 0).click())
  stepLook(1)
  expect(opened).toEqual(["keep image", "image", "table"])
})

test("no step where no block opened Quick Look, or once it closed", () => {
  const { opened, look } = panes()
  expect(stepLook(1)).toBe(false)
  act(() => look("Thread", 2).click())
  forgetLook()
  expect(stepLook(-1)).toBe(false)
  expect(opened).toEqual(["diagram"])
})

test("what Quick Look shows by another road has no steps, and the next block it opens has", () => {
  const { opened, look } = panes()
  act(() => look("Thread", 0).click())
  settleLook()
  expect(isLooked(look("Thread", 0))).toBe(true)
  // A file of Files shows in its place.
  settleLook()
  expect(stepLook(1)).toBe(false)
  act(() => look("Thread", 2).click())
  settleLook()
  expect(isLooked(look("Thread", 2))).toBe(true)
  expect(isLooked(look("Thread", 1))).toBe(false)
  expect(opened).toEqual(["image", "diagram"])
})

test("a step from a block hidden since goes on to the next one, not the Pane's first", () => {
  const { opened, look } = panes()
  look("Thread", 2).scrollIntoView = vi.fn()
  act(() => look("Thread", 1).click())
  look("Thread", 1).checkVisibility = () => false
  stepLook(1)
  expect(opened).toEqual(["table", "diagram"])
})

test("a step stays in its Pane: the last block of one does not step to the next Pane's", () => {
  const { opened, look } = panes()
  act(() => look("Thread", 2).click())
  expect(stepLook(1)).toBe(true)
  expect(opened).toEqual(["diagram"])
})

test("Quick Look's keys have one owner: its tile alone steps and forgets, no block listens for them", () => {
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
      /\b(?:stepLook|forgetLook|settleLook)\(/.test(readFileSync(file, "utf8"))
    )
    .map((file) => relative(root, file))
    .sort()
  expect(callers).toEqual([
    "client/ui/src/components/look-buttons.tsx",
    "client/web/src/window/Peek.tsx",
  ])
})
