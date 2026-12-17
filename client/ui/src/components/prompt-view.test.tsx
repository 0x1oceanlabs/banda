// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test } from "vitest"
import { type DrawChip, PromptView } from "./prompt-view"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
let root: ReturnType<typeof createRoot> | undefined
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
})
afterEach(() => {
  act(() => root?.unmount())
  document.body.replaceChildren()
})

function drawn(text: string, chip?: DrawChip) {
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  act(() =>
    root!.render(
      <PromptView
        text={text}
        known={{ subagents: new Set(["Kim"]) }}
        chip={chip}
      />
    )
  )
  return host.firstElementChild!
}

test("a prompt reads as the composer showed it: a block a line", () => {
  const view = drawn(
    "> two checks wait:\n>\n> - rename an account\nlet us fix it\n- one\n# Title\n---\n\n<Foo>   spaced"
  )
  expect([...view.children].map((block) => block.tagName)).toEqual([
    "BLOCKQUOTE",
    "BLOCKQUOTE",
    "BLOCKQUOTE",
    "P",
    "DIV",
    "H1",
    "DIV",
    "P",
    "P",
  ])
  // A quote keeps the words after its mark, and a line after it is apart.
  expect(view.children[2]!.textContent).toBe("- rename an account")
  expect(view.children[3]!.textContent).toBe("let us fix it")
  expect(view.children[4]!.textContent).toBe("•one")
  // HTML and spaces are the words as written.
  expect(view.lastElementChild!.textContent).toBe("<Foo>   spaced")
})

test("styles, code and chips are the composer's", () => {
  const view = drawn(
    "**bold** *it* ~~gone~~ `a*b*` see @src/card.ts\n```ts\nlet a = 1\n```"
  )
  expect(view.querySelector("strong")!.textContent).toBe("bold")
  expect(view.querySelector("em")!.textContent).toBe("it")
  expect(view.querySelector("s")!.textContent).toBe("gone")
  expect(view.querySelector("p code")!.textContent).toBe("a*b*")
  const chip = view.querySelector("[data-chip=file]")!
  expect(chip.getAttribute("title")).toBe("src/card.ts")
  expect(chip.textContent).toBe("card.ts")
  expect(view.querySelector("pre")!.textContent).toBe("let a = 1")
})

test("a chip of the host's own is drawn as it says; a label it knows not stays words", () => {
  const view = drawn(
    "(about sub-agent 'Kim') and (about sub-agent 'Ann')",
    (kind, value) => kind === "subagent" && <mark>{value}</mark>
  )
  expect(view.querySelector("mark")!.textContent).toBe("Kim")
  expect(view.textContent).toContain("(about sub-agent 'Ann')")
})

test("an empty line of a quote keeps its height", () => {
  const view = drawn("> one\n>\n> two")
  expect(view.children[1]!.querySelector("br")).not.toBeNull()
})
