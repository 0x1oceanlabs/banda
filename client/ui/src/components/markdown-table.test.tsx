// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { Markdown } from "./markdown"
import { tableCopied } from "../lib/markdown-copy"
import { MarkdownTables, TABLE_ROWS } from "./markdown-table"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
let root: ReturnType<typeof createRoot> | undefined
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
})
afterEach(() => {
  act(() => root?.unmount())
  document.body.replaceChildren()
})

/** A reply with a table of `rows` rows under its head of two columns. */
function reply(rows: number) {
  const body = Array.from({ length: rows }, (_, at) => `| r${at} | v ${at} |`)
  return ["| name | value |", "|---|---|", ...body].join("\n")
}

async function drawn(text: string) {
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  await act(async () => {
    root!.render(<Markdown>{text}</Markdown>)
  })
  return host
}

test("a reply's table is drawn in Banda's own box, Copy above it, and Streamdown's wrapper and its hover actions are gone (ADR 0193, #3522)", async () => {
  const host = await drawn(reply(2))
  const box = host.querySelector("[data-table-box]")
  expect(box?.querySelector("table")).not.toBeNull()
  expect(host.querySelector('[data-streamdown="table-wrapper"]')).toBeNull()
  expect(host.querySelector('[aria-label="Copy table"]')).not.toBeNull()
  // A short table says no size and has nothing to expand.
  expect(host.textContent).not.toContain("rows ·")
  expect(host.querySelector("[aria-expanded]")).toBeNull()
})

test("a longer table says its size under it, and Expand all rows grows it in place and folds it back", async () => {
  const host = await drawn(reply(TABLE_ROWS + 14))
  expect(host.textContent).toContain(`${TABLE_ROWS + 14} rows · 2 columns`)
  const box = host.querySelector("[data-table-box]")!
  const expand = host.querySelector<HTMLButtonElement>("[aria-expanded]")!
  expect(expand.textContent).toBe("Expand all rows")
  expect(box.hasAttribute("data-all")).toBe(false)
  await act(async () => expand.click())
  expect(box.hasAttribute("data-all")).toBe(true)
  expect(expand.textContent).toBe("Fold")
  await act(async () => expand.click())
  expect(box.hasAttribute("data-all")).toBe(false)
})

test("Copy writes the table by tabs and lines, its HTML beside", async () => {
  const host = await drawn(reply(2))
  const { text, html } = tableCopied(host.querySelector("table")!)!
  expect(text).toBe("name\tvalue\nr0\tv 0\nr1\tv 1")
  expect(html).toContain("<table>")
  // Clean, as a selection's: none of the page's own attributes.
  expect(html).not.toContain("data-streamdown")
})

test("with a host, Quick Look and Open as Pane stand above each table and name which of the reply's tables it is", async () => {
  const [look, keep] = [vi.fn(), vi.fn()]
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  await act(async () => {
    root!.render(
      <MarkdownTables look={look} keep={keep}>
        <Markdown>{`${reply(1)}\n\nAnd then:\n\n${reply(2)}`}</Markdown>
      </MarkdownTables>
    )
  })
  const buttons = (name: string) => [
    ...host.querySelectorAll<HTMLButtonElement>(`[aria-label="${name}"]`),
  ]
  expect(buttons("Quick Look")).toHaveLength(2)
  await act(async () => buttons("Quick Look")[1].click())
  await act(async () => buttons("Open as Pane")[0].click())
  expect(look.mock.calls).toEqual([[1]])
  expect(keep.mock.calls).toEqual([[0]])
})

test("with no host, as in a file's Markdown, a table has Copy alone", async () => {
  const host = await drawn(reply(2))
  expect(host.querySelector('[aria-label="Quick Look"]')).toBeNull()
  expect(host.querySelector('[aria-label="Open as Pane"]')).toBeNull()
})
