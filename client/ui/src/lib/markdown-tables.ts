/**
 * The tables of Markdown an Agent wrote, read as GFM reads them (ADR
 * 0193, decision 2; #3522): a reply's table, looked at whole, is found
 * again in its message's text by its place among them, as the page draws
 * them in that order.
 */
import type { Element, ElementContent, Root } from "hast"
import { bodyOf } from "./markdown-html"

/** The `nth` table of `markdown`, from 0, as rows of its cells' words,
 * its head first. Count only the tables the page draws in the body,
 * including HTML and leaving notes out, as `MarkdownTable` does (#4070). */
export function tableOf(markdown: string, nth: number): string[][] | null {
  let at = 0
  const find = (node: Root | Element): Element | undefined => {
    for (const child of node.children) {
      if (child.type !== "element") continue
      if (
        child.tagName === "section" &&
        child.properties.dataFootnotes !== undefined
      )
        continue
      if (child.tagName === "table" && at++ === nth) return child
      const found = find(child)
      if (found) return found
    }
  }
  const table = find(bodyOf(markdown))
  if (!table) return null
  // Only the rows of this table. A table inside a cell has its own turn
  // in the order above.
  return elements(table)
    .flatMap(elements)
    .filter((row) => row.tagName === "tr")
    .map((row) => elements(row).map(words))
}

function elements(node: Element): Element[] {
  return node.children.filter((child) => child.type === "element")
}

function words(node: ElementContent): string {
  if (node.type === "text") return node.value
  if (node.type !== "element") return ""
  if (node.tagName === "br") return "\n"
  if (node.tagName === "img") return String(node.properties.alt ?? "")
  return node.children.map(words).join("")
}

/** Rows as CSV (RFC 4180): a cell with a comma, a quote or a line break
 * in quotes, its quotes doubled. */
export function csvOf(rows: readonly (readonly string[])[]): string {
  const cell = (text: string) =>
    /[",\r\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text
  return rows.map((row) => `${row.map(cell).join(",")}\r\n`).join("")
}
