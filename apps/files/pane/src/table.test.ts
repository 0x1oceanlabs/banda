import { expect, test } from "vitest"
import {
  delimiterWord,
  numericColumns,
  parseRows,
  RowStarts,
  shownCell,
  sniff,
  sortAfter,
  sortedRows,
  sortOf,
  widthsOf,
} from "./table"

const bytes = (text: string) => new TextEncoder().encode(text)

test("a row's cells are parted by the delimiter, and a quoted cell holds it, a line break and a quote written twice", () => {
  const text = [
    "name,notes,count",
    'pear,"sweet, green",3',
    '"plum","said ""ripe""",4',
    'fig,"two\nlines",5',
    'kiwi,,"6"',
  ].join("\r\n")
  expect(parseRows(text + "\r\n", ",")).toEqual([
    ["name", "notes", "count"],
    ["pear", "sweet, green", "3"],
    ["plum", 'said "ripe"', "4"],
    ["fig", "two\nlines", "5"],
    ["kiwi", "", "6"],
  ])
  // No line break at the end: the last row is there all the same.
  expect(parseRows("a\tb\n1\t2", "\t")).toEqual([
    ["a", "b"],
    ["1", "2"],
  ])
  expect(parseRows("", ",")).toEqual([])
  expect(parseRows("a,\n", ",")).toEqual([["a", ""]])
  // A quote inside a plain cell is the cell's, and a CR in quotes too.
  expect(parseRows('5" screen,"a\r"\n', ",")).toEqual([['5" screen', "a\r"]])
})

test("the delimiter is the one that parts the first rows alike", () => {
  expect(sniff("a,b,c\n1,2,3\n4,5,6\n")).toBe(",")
  expect(sniff("a\tb\n1\t2\n")).toBe("\t")
  expect(sniff("name;price\npear;1,5\nplum;2,25\n")).toBe(";")
  // Commas inside quotes part nothing.
  expect(sniff('"a, b";c\n"d, e";f\n')).toBe(";")
  // A TSV of one column is still a TSV; a lone word is a comma's.
  expect(sniff("words\nmore\n", "tsv")).toBe("\t")
  expect(sniff("words\n")).toBe(",")
  // A cut last line does not count.
  expect(sniff("a|b|c\n1|2|3\n4|5")).toBe("|")
})

test("rows start where a line break outside quotes ends the last, however the bytes come in pieces", () => {
  const text = 'h1,h2\r\n"a\nb",1\r\nc,"x""y"\r\n\r\nd,2'
  const whole = bytes(text)
  for (const size of [1, 3, 7, whole.length]) {
    const starts = new RowStarts(",")
    for (let at = 0; at < whole.length; at += size)
      starts.push(whole.subarray(at, at + size))
    expect(starts.count).toBe(5)
    const rows = Array.from({ length: starts.count }, (_, n) =>
      new TextDecoder().decode(whole.subarray(starts.start(n), starts.end(n)))
    )
    expect(rows).toEqual([
      "h1,h2\r\n",
      '"a\nb",1\r\n',
      'c,"x""y"\r\n',
      "\r\n",
      "d,2",
    ])
    expect(parseRows(rows[1], ",")).toEqual([["a\nb", "1"]])
  }
  // A line break at the very end starts no row.
  const ended = new RowStarts(",")
  ended.push(bytes("a\nb\n"))
  expect(ended.count).toBe(2)
})

test("past its most rows it stops, and the last row kept ends where it stopped", () => {
  const starts = new RowStarts(",", 2)
  starts.push(bytes("a\nb\nc\nd\n"))
  expect(starts.count).toBe(2)
  expect(starts.full).toBe(true)
  expect(starts.end(1)).toBe(4)
})

test("a column is as wide as its widest cell, within bounds, and one of numbers is told", () => {
  const rows = [
    ["id", "name", "price"],
    ["1", "a very long name indeed", "1,200.50"],
    ["22", "b", "-3e2"],
    ["3", "two\nlines", ""],
  ]
  const measure = (text: string) => text.length * 10
  expect(widthsOf(rows, measure, 30, 200)).toEqual([30, 200, 80])
  expect(numericColumns(rows)).toEqual([true, false, true])
  expect(numericColumns([["a"], ["1.2.3"]])).toEqual([false])
  expect(shownCell("two\r\nlines")).toBe("two ↵ lines")
})

test("a table's foot names its delimiter only where its name does not say it (#3522)", () => {
  expect(delimiterWord(",", "csv")).toBeNull()
  expect(delimiterWord("\t", "tsv")).toBeNull()
  expect(delimiterWord(";", "csv")).toBe("parted by semicolons")
  expect(delimiterWord(",", "txt")).toBe("parted by commas")
})

test("a header's click sorts its column upward, then down, then not at all", () => {
  expect(sortAfter(null, 2)).toEqual({ column: 2, down: false })
  expect(sortAfter({ column: 2, down: false }, 2)).toEqual({
    column: 2,
    down: true,
  })
  expect(sortAfter({ column: 2, down: true }, 2)).toBeNull()
  expect(sortAfter({ column: 2, down: true }, 0)).toEqual({
    column: 0,
    down: false,
  })
})

test("a sort a Pane kept is read back, and anything else is no sort", () => {
  expect(sortOf({ column: 1, down: true })).toEqual({ column: 1, down: true })
  expect(sortOf({ column: 0 })).toEqual({ column: 0, down: false })
  for (const kept of [null, 3, "a", { column: -1 }, { column: 1.5 }, {}])
    expect(sortOf(kept)).toBeNull()
})

test("a column of numbers sorts by their values, empty cells last, the header first", () => {
  const rows = [
    ["name", "count"],
    ["a", "1,200"],
    ["b", ""],
    ["c", "-3"],
    ["d", "45%"],
    ["e", "9"],
  ]
  const names = (sorted: string[][]) => sorted.map((row) => row[0])
  expect(names(sortedRows(rows, { column: 1, down: false }))).toEqual([
    "name",
    "c",
    "e",
    "d",
    "a",
    "b",
  ])
  expect(names(sortedRows(rows, { column: 1, down: true }))).toEqual([
    "name",
    "a",
    "d",
    "e",
    "c",
    "b",
  ])
  expect(rows[1][0]).toBe("a")
})

test("a column of words sorts as words go, with numbers in them in order, rows alike keeping theirs", () => {
  const rows = [["file"], ["item10"], ["Item2"], ["item1"], ["b"], ["B"]]
  expect(
    sortedRows(rows, { column: 0, down: false }).map((row) => row[0])
  ).toEqual(["file", "b", "B", "item1", "Item2", "item10"])
  expect(sortedRows([], { column: 0, down: false })).toEqual([])
})

test("in a column of numbers and words the numbers come first, by their values", () => {
  const rows = [["amount"], ["n/a"], ["45"], ["1,200"], ["9"]]
  expect(
    sortedRows(rows, { column: 0, down: false }).map((row) => row[0])
  ).toEqual(["amount", "9", "45", "1,200", "n/a"])
})
