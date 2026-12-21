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

test("HTML tables keep their place among the body tables and a note's table is left out (#4070)", () => {
  const text = [
    "<!-- <table> -->",
    '<table class="numbers">',
    "<thead><tr><th>City</th><th>Total</th></tr></thead>",
    "<tbody><tr><td><strong>North &amp; South</strong></td><td>42</td></tr></tbody>",
    "</table>",
    "",
    "Said[^n].",
    "",
    "[^n]: A note:",
    "",
    "    | in | note |",
    "    |---|---|",
    "    | 0 | 0 |",
    "",
    "| a | b |",
    "|---|---|",
    "| 1 | 2 |",
  ].join("\n")
  expect(tableOf(text, 0)).toEqual([
    ["City", "Total"],
    ["North & South", "42"],
  ])
  expect(tableOf(text, 1)).toEqual([
    ["a", "b"],
    ["1", "2"],
  ])
  expect(tableOf(text, 2)).toBeNull()
})

test("the header fixes the width of every row and a break stays inside its CSV cell", () => {
  const rows = tableOf(
    [
      "| Phase | City | Count |",
      "| --- | --- | ---: |",
      "| Start | Тула<br>центр | 12 | extra |",
      "| End | **Омск** |",
    ].join("\n"),
    0
  )
  expect(rows).toEqual([
    ["Phase", "City", "Count"],
    ["Start", "Тула\nцентр", "12"],
    ["End", "Омск", ""],
  ])
  expect(csvOf(rows!)).toBe(
    'Phase,City,Count\r\nStart,"Тула\nцентр",12\r\nEnd,Омск,\r\n'
  )
})

test("comments and quoted tags cannot switch the table selected for Save (#4070)", () => {
  const text = [
    "<!--",
    "<table><tr><td>false</td></tr></table>",
    "-->",
    '<span title="<table>">Example</span>',
    REPLY,
  ].join("\n\n")
  expect(tableOf(text, 0)).toEqual(tableOf(REPLY, 0))
  expect(tableOf(text, 1)).toEqual(tableOf(REPLY, 1))
  expect(tableOf(text, 2)).toBeNull()
})
