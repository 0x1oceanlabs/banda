/**
 * The tables of Markdown an Agent wrote, read as GFM reads them (ADR
 * 0193, decision 2; #3522): a reply's table, looked at whole, is found
 * again in its message's text by its place among them, as the page draws
 * them in that order.
 */
import type { Nodes, Table } from "mdast"
import { fromMarkdown } from "mdast-util-from-markdown"
import { gfmFromMarkdown } from "mdast-util-gfm"
import { toString } from "mdast-util-to-string"
import { gfm } from "micromark-extension-gfm"

/** The `nth` table of `markdown`, from 0, as rows of its cells' words,
 * its head first; none where it has fewer tables. */
export function tableOf(markdown: string, nth: number): string[][] | null {
  const tree = fromMarkdown(markdown, {
    extensions: [gfm()],
    mdastExtensions: [gfmFromMarkdown()],
  })
  const tables: Table[] = []
  const walk = (node: Nodes) => {
    if (node.type === "table") tables.push(node)
    else if ("children" in node) node.children.forEach(walk)
  }
  walk(tree)
  return (
    tables[nth]?.children.map((row) =>
      row.children.map((cell) => toString(cell))
    ) ?? null
  )
}

/** Rows as CSV (RFC 4180): a cell with a comma, a quote or a line break
 * in quotes, its quotes doubled. */
export function csvOf(rows: readonly (readonly string[])[]): string {
  const cell = (text: string) =>
    /[",\r\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text
  return rows.map((row) => `${row.map(cell).join(",")}\r\n`).join("")
}
