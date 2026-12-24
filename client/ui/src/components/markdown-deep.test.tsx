// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { rangeMarkdown } from "../lib/markdown-copy"
import { toldBy } from "../lib/told-by"
import { Markdown } from "./markdown"

/** What a link throws as it is drawn; none, drawn. */
const { broken } = vi.hoisted(() => ({ broken: {} as { by?: Error } }))
vi.mock("./markdown-link", async (original) => ({
  ...(await original<typeof import("./markdown-link")>()),
  MarkdownLink: () => {
    if (broken.by) throw broken.by
    return null
  },
}))

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
const TOO_DEEP = "a text nested too deep to draw shows as written"
let root: ReturnType<typeof createRoot>
let host: HTMLElement
/** What the boundary said of each error it caught. */
let told: (string | undefined)[]
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
  told = []
  broken.by = undefined
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host, {
    onCaughtError: (_, { errorBoundary }) => told.push(toldBy(errorBoundary)),
  })
})
afterEach(() => {
  act(() => root.unmount())
  document.body.replaceChildren()
})

const draw = (text: string, streaming = false) =>
  act(async () =>
    root.render(<Markdown streaming={streaming}>{text}</Markdown>)
  )
const asWritten = () => host.querySelector('[data-slot="as-written"]')

test.each([
  ["tags", "<div>".repeat(20_000)],
  ["quotes", ">".repeat(20_000)],
  // Out of stack in a regular expression, which is a SyntaxError.
  ["lists", "- ".repeat(1200)],
  // The parsers take it, and drawing it would run the page out of stack.
  ["quotes the parsers take", ">".repeat(600)],
  ["a formula", `$$\n${"\\sqrt{".repeat(200)}x${"}".repeat(200)}\n$$\n\n`],
])(
  "%s nested too deep to draw show as written and are no Problem; the next text is drawn (#5185)",
  async (_, deep) => {
    await draw(`${deep} the end`)
    expect(asWritten()?.textContent).toBe(`${deep} the end`)
    expect(told).toEqual([TOO_DEEP])

    await draw("**bold**")
    expect(asWritten()).toBeNull()
    expect(host.querySelector('[data-streamdown="strong"]')).not.toBeNull()
  }
)

test("while it streams, a text too deep grows as written and is tried once more at its end (#5185)", async () => {
  let text = "<div>".repeat(20_000)
  for (let word = 0; word < 5; word++) await draw((text += ` ${word}`), true)
  expect(asWritten()?.textContent).toBe(text)
  expect(told).toEqual([TOO_DEEP])

  await draw(`${text} the end`)
  expect(asWritten()?.textContent).toBe(`${text} the end`)
  expect(told).toHaveLength(2)
})

test("a text that grows too deep as it streams goes to as written, and the page goes on (#5185)", async () => {
  for (let deep = 100; deep <= 2000; deep += 100)
    await draw(">".repeat(deep), true)
  expect(asWritten()).not.toBeNull()
  expect(told).toEqual([TOO_DEEP])
  await draw("**bold**")
  expect(host.querySelector('[data-streamdown="strong"]')).not.toBeNull()
})

test("a text that could not be drawn as it streamed is drawn at its end, though no word came (#5185)", async () => {
  const text = "a [link](https://banda.so)"
  broken.by = new Error("not yet")
  await draw(text, true)
  expect(asWritten()).not.toBeNull()
  broken.by = undefined
  await draw(text)
  expect(asWritten()).toBeNull()
})

test("a text shown as written is copied by the page, as it is Markdown already (#5185)", async () => {
  await draw(`# Title\n\n- **two**\n\n${"<div>".repeat(20_000)}`)
  const all = document.createRange()
  all.selectNodeContents(host)
  expect(rangeMarkdown(all, document.body)).toBeNull()
})

test("a fault in drawing a text shows it as written too, and is a Problem (#5185)", async () => {
  broken.by = new RangeError("Invalid array length")
  await draw("a [link](https://banda.so)")
  expect(asWritten()?.textContent).toBe("a [link](https://banda.so)")
  expect(told).toEqual([undefined])
})
