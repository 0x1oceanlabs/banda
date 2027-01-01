// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { Markdown } from "./markdown"
import { tableCopied } from "../lib/markdown-copy"
import { tableOf } from "../lib/markdown-tables"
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
  // A short table has nothing more to show.
  expect(host.textContent).not.toContain("Show all")
})

test("of a longer table ten rows show, and one button under it shows all and less (#5915)", async () => {
  const host = await drawn(reply(TABLE_ROWS + 4))
  const box = host.querySelector("[data-table-box]")!
  const more = [...host.querySelectorAll("button")].at(-1)!
  expect(more.textContent).toBe("Show all 14 rows")
  expect(box.hasAttribute("data-all")).toBe(false)
  // The rows that do not show are copied too.
  expect(tableCopied(host.querySelector("table")!)!.text).toContain("r13\tv 13")
  await act(async () => more.click())
  expect(box.hasAttribute("data-all")).toBe(true)
  expect(more.textContent).toBe("Show less")
  await act(async () => more.click())
  expect(box.hasAttribute("data-all")).toBe(false)
})

test("the rows past the tenth fold, counted over all a table's bodies (#5915)", async () => {
  const body = (from: number) =>
    `<tbody>${Array.from({ length: 6 }, (_, at) => `<tr><td>r${from + at}</td></tr>`).join("")}</tbody>`
  const host = await drawn(`<table>${body(0)}${body(6)}</table>`)
  expect(host.textContent).toContain("Show all 12 rows")
  expect(marked(host, "data-tenth")).toEqual(["r9"])
  expect(marked(host, "data-past")).toEqual(["r10", "r11"])
})

/** The words of the cells that carry `mark`. */
const marked = (host: Element, mark: string) =>
  [...host.querySelectorAll(`[${mark}]`)].map((cell) => cell.textContent)

test("a short cell stays on one line, and a longer one wraps (#5915)", async () => {
  const host = await drawn(
    "| Task | State |\n|---|---|\n| Local checks of the branch | PR is open |"
  )
  expect(marked(host, "data-short")).toEqual(["Task", "State", "PR is open"])
  expect(marked(host, "data-breaks")).toEqual([])
})

test("only a word too long for a column may break, as a path's (#5915)", async () => {
  const path = "client/ui/src/components/markdown-table.tsx"
  const host = await drawn(
    `| File | Note |\n|---|---|\n| ${path} | Infrastructure for developers |`
  )
  expect(marked(host, "data-breaks")).toEqual([path])
})

test("lines of one cell are no one long word (#5915)", async () => {
  const host = await drawn(
    "| Parts |\n|---|\n| Infrastructure<br>Documentation<br>Localization |"
  )
  expect(host.querySelector("td br")).not.toBeNull()
  expect(marked(host, "data-breaks")).toEqual([])
})

test("a cell whose words come later, as a file's name, is read again", async () => {
  const host = await drawn(reply(1))
  const cell = host.querySelector("td")!
  expect(cell.hasAttribute("data-short")).toBe(true)
  await act(async () => cell.append(" (a-very-long-design-note-name.md)"))
  expect(cell.hasAttribute("data-short")).toBe(false)
})

test("a column of numbers stands at the right, unless the Markdown aligns it, and only while all its cells are numbers (#5915)", async () => {
  const text =
    "| Name | ms | Cost | Left |\n|---|---|---|:--|\n| a | 12 | $7.40 | 3 |\n| b | 7 | — | 4 |"
  const host = await drawn(text)
  expect(marked(host, "data-number")).toEqual([
    ...["ms", "Cost"],
    ...["12", "$7.40"],
    ...["7", "—"],
  ])
  // A later row may change what a column is, in the rows drawn before it.
  await act(async () => {
    root!.render(<Markdown>{`${text}\n| c | none | $1 | 5 |`}</Markdown>)
  })
  expect(marked(host, "data-number")).toEqual(["Cost", "$7.40", "—", "$1"])
  // Right or left, a number stays on one line.
  expect(marked(host, "data-short")).toContain("5")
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
  const show = vi.fn()
  const text = [
    "<!-- <table> -->",
    "<table><tr><td>raw</td></tr></table>",
    reply(1),
    "And then:",
    reply(2),
  ].join("\n\n")
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  await act(async () => {
    root!.render(
      <MarkdownTables show={show}>
        <Markdown>{text}</Markdown>
      </MarkdownTables>
    )
  })
  const buttons = (name: string) => [
    ...host.querySelectorAll<HTMLButtonElement>(`[aria-label="${name}"]`),
  ]
  expect(buttons("Quick Look")).toHaveLength(3)
  await act(async () => buttons("Quick Look")[2].click())
  await act(async () => buttons("Open as Pane")[0].click())
  expect(show.mock.calls).toEqual([
    [2, undefined],
    [0, true],
  ])
  for (const [nth] of show.mock.calls) {
    const drawn = host.querySelectorAll("table")[nth]
    expect(tableOf(text, nth)).toEqual(
      [...drawn.rows].map((row) =>
        [...row.cells].map((cell) => cell.textContent)
      )
    )
  }
})

test("with no host, as in a file's Markdown, a table has Copy alone", async () => {
  const host = await drawn(reply(2))
  expect(host.querySelector('[aria-label="Quick Look"]')).toBeNull()
  expect(host.querySelector('[aria-label="Open as Pane"]')).toBeNull()
})
