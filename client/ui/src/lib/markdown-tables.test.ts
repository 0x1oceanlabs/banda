import { expect, test } from "vitest"
import { csvOf, tableOf } from "./markdown-tables"

const REPLY = [
  "Two tables, and one that is code:",
  "",
  "| a | b |",
  "|---|---|",
  "| 1 | **2** |",
  "",
  "```md",
  "| not | a table |",
  "|---|---|",
  "```",
  "",
  "> | c | d |",
  "> |---|---|",
  "> | 3 | `x \\| y` |",
].join("\n")

test("a reply's tables are found again in its text by their order, code left out (ADR 0193, #3522)", () => {
  expect(tableOf(REPLY, 0)).toEqual([
    ["a", "b"],
    ["1", "2"],
  ])
  expect(tableOf(REPLY, 1)).toEqual([
    ["c", "d"],
    ["3", "x | y"],
  ])
  expect(tableOf(REPLY, 2)).toBeNull()
  expect(tableOf("no table", 0)).toBeNull()
})

test("a table as CSV quotes a cell with a comma, a quote or a line break", () => {
  expect(
    csvOf([
      ["name", "note"],
      ["a, b", 'say "hi"'],
      ["plain", "two\nlines"],
    ])
  ).toBe('name,note\r\n"a, b","say ""hi"""\r\nplain,"two\nlines"\r\n')
})
