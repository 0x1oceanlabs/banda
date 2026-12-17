// @vitest-environment happy-dom
import type { Status } from "@banda/contract"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { holdFor } from "@banda/ui/hooks/use-hold"
import type { Label } from "@banda/ui/pane"
import { followStale, LOOKS } from "./stale"
import { IN_USE, writingOn } from "./writing"

const { toast, dismiss } = vi.hoisted(() => ({
  toast: vi.fn(),
  dismiss: vi.fn(),
}))
vi.mock("@banda/ui/components/sonner", () => ({
  toast: Object.assign(toast, { dismiss }),
}))

const OLD = "0.1790.0"
const SAID = "Banda was updated. Reload to go on."

beforeEach(() => void vi.useFakeTimers())
afterEach(() => {
  vi.useRealTimers()
  vi.clearAllMocks()
  document.body.replaceChildren()
})

/** A page of release `mine` at a door, and what it does and is told. */
function page(mine: string | undefined, kept: Map<string, string> = new Map()) {
  const heard: ((status: Status) => void)[] = []
  const own = {
    writing: false,
    door: async (): Promise<string | undefined> => "arc",
    load: vi.fn(),
    kept,
  }
  followStale(
    { watch: (hear) => (heard.push(hear), () => {}) },
    {
      mine,
      writing: () => own.writing,
      door: () => own.door(),
      load: own.load,
      kept: () => ({
        getItem: (key) => kept.get(key) ?? null,
        setItem: (key, value) => void kept.set(key, value),
      }),
    }
  )
  const says = (status: object) =>
    heard.forEach((hear) => hear(status as Status))
  return {
    ...own,
    own,
    opens: (version?: string) => says({ state: "open", version }),
    away: () => says({ state: "lost", retryIn: 1 }),
  }
}

const aLook = () => vi.advanceTimersByTimeAsync(LOOKS)

test("a page older than its machine's Banda loads itself again, with nothing written on it", async () => {
  const { opens, load } = page(OLD)
  opens("0.1790.0")
  await aLook()
  expect(load).not.toHaveBeenCalled()
  opens("0.1791.0")
  await aLook()
  expect(load).toHaveBeenCalledTimes(1)
  expect(toast).not.toHaveBeenCalled()
})

test("while something is written it says so once, with Reload, and loads itself as that ends", async () => {
  const { own, opens, load } = page(OLD)
  own.writing = true
  opens("0.1791.0")
  await aLook()
  await aLook()
  expect(toast).toHaveBeenCalledTimes(1)
  expect(toast).toHaveBeenCalledWith(
    SAID,
    expect.objectContaining({
      duration: Infinity,
      action: { label: "Reload", onClick: load },
    })
  )
  expect(load).not.toHaveBeenCalled()
  own.writing = false
  await aLook()
  expect(load).toHaveBeenCalledTimes(1)
})

test("a page that comes back old loads itself no second time for that release, and says so", async () => {
  const first = page(OLD)
  first.opens("0.1791.0")
  await aLook()
  expect(first.load).toHaveBeenCalledTimes(1)
  const again = page(OLD, first.kept)
  again.opens("0.1791.0")
  await aLook()
  await aLook()
  expect(again.load).not.toHaveBeenCalled()
  expect(toast).toHaveBeenCalledTimes(1)
  // The next release is another matter.
  again.opens("0.1792.0")
  await aLook()
  expect(again.load).toHaveBeenCalledTimes(1)
})

test("a tab that keeps nothing never loads itself, and says so", async () => {
  const kept = new Map<string, string>()
  kept.set = () => {
    throw new Error("no storage")
  }
  const { opens, load } = page(OLD, kept)
  opens("0.1791.0")
  await aLook()
  expect(load).not.toHaveBeenCalled()
  expect(toast).toHaveBeenCalledWith(SAID, expect.anything())
})

test("the page stays while its machine is away, or its door does not answer", async () => {
  const { own, opens, away, load } = page(OLD)
  opens("0.1791.0")
  away()
  await aLook()
  opens("0.1791.0")
  own.door = async () => undefined
  await aLook()
  expect(load).not.toHaveBeenCalled()
  own.door = async () => "arc"
  await aLook()
  expect(load).toHaveBeenCalledTimes(1)
})

test("a build no release names never loads itself, and neither does an engine's", async () => {
  for (const [mine, theirs] of [
    [undefined, "0.1791.0"],
    ["0.1.0", "0.1791.0"],
    ["0.0.0-local", "0.1791.0"],
    ["0.1790.0", "0.1.0"],
    ["0.1790.0", undefined],
    ["0.1791.0", "0.1790.0"],
  ]) {
    const { opens, load } = page(mine)
    opens(theirs)
    await aLook()
    expect(load).not.toHaveBeenCalled()
  }
  expect(toast).not.toHaveBeenCalled()
})

test("one look at a time asks a slow door, and the page loads once", async () => {
  const { own, opens, load } = page(OLD)
  let answer: (machine: string) => void = () => {}
  const door = vi.fn(() => new Promise<string>((done) => void (answer = done)))
  own.door = door
  opens("0.1791.0")
  await aLook()
  await aLook()
  await aLook()
  expect(door).toHaveBeenCalledTimes(1)
  answer("arc")
  await aLook()
  expect(load).toHaveBeenCalledTimes(1)
})

/** A page with `html`, whose Panes say `labels`, and whether anything is
 * written on it a while after the Person's last touch. */
function written(html = "") {
  document.body.innerHTML = html
  const labels = new Map<string, Label | null>()
  const writing = writingOn(document, () => labels)
  const field = document.querySelector<HTMLElement>("[data-field]")!
  return {
    labels,
    writing,
    field,
    /** The Person types `words` in the field. */
    types: (words: string) => {
      if ("value" in field) field.value = words
      else field.textContent = words
      field.dispatchEvent(new InputEvent("input", { bubbles: true }))
    },
    later: () => {
      vi.advanceTimersByTime(IN_USE)
      return writing()
    },
  }
}

test("a page nobody touched is not written on, though a field holds an old draft", () => {
  const { writing } = written("<textarea data-field>from before</textarea>")
  expect(writing()).toBe(false)
})

test.each([
  "<textarea data-field></textarea>",
  '<div data-field contenteditable="true"></div>',
])("words typed in %s are written until sent or gone", (html) => {
  const { types, later, field } = written(html)
  types("a plan")
  expect(later()).toBe(true)
  types("")
  expect(later()).toBe(false)
  types("a plan")
  field.remove()
  expect(later()).toBe(false)
})

test("a line the page took and shows anew is written no more, a message changed under the Person is", () => {
  const line = written("<input data-field>")
  line.types("example.com")
  expect(line.later()).toBe(true)
  ;(line.field as HTMLInputElement).value = "https://example.com/"
  expect(line.later()).toBe(false)

  const message = written('<div data-field contenteditable="true"></div>')
  message.types("look at @pl")
  message.field.textContent = "look at plan.md"
  expect(message.later()).toBe(true)
})

test("a word half composed in a field that went is written no more", () => {
  const { field, later } = written("<textarea data-field></textarea>")
  field.dispatchEvent(new Event("compositionstart", { bubbles: true }))
  expect(later()).toBe(true)
  field.remove()
  expect(later()).toBe(false)
})

test("what saves itself as it is typed counts by its Pane's word", () => {
  const { types, later, labels } = written(
    "<div data-saves><textarea data-field></textarea></div>"
  )
  types("# Plan")
  expect(later()).toBe(false)
  labels.set("e1", { title: "plan.md", detail: null, edits: "unsaved" })
  expect(later()).toBe(true)
  labels.set("e1", { title: "plan.md", detail: null })
  expect(later()).toBe(false)
})

test("a word half composed, a touch just now and a part that holds the page count", async () => {
  const { writing, later, field } = written("<textarea data-field></textarea>")
  const on = (event: string) =>
    field.dispatchEvent(new Event(event, { bubbles: true }))
  on("compositionstart")
  expect(later()).toBe(true)
  on("compositionend")
  expect(later()).toBe(false)
  on("keydown")
  expect(writing()).toBe(true)
  expect(later()).toBe(false)

  let sent = () => {}
  const going = holdFor(() => new Promise<void>((done) => void (sent = done)))
  expect(writing()).toBe(true)
  sent()
  await going
  expect(writing()).toBe(false)
})
