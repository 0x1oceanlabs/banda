import { expect, test } from "vitest"
import { ClipboardWrites } from "./clipboard"

const base64 = (text: string) => Buffer.from(text).toString("base64")
const osc52 = (text: string, end = "\x07") => `\x1b]52;c;${base64(text)}${end}`

test("a program puts text on the clipboard, ended by BEL or ST", () => {
  const writes = new ClipboardWrites()
  expect(writes.read(`ls\r\n${osc52("hello")}$ `)).toEqual(["hello"])
  expect(writes.read(osc52("привет 👋", "\x1b\\"))).toEqual(["привет 👋"])
  expect(writes.read(osc52("a") + "x" + osc52("b"))).toEqual(["a", "b"])
})

test("a sequence cut between pieces is put together", () => {
  const writes = new ClipboardWrites()
  const whole = `before ${osc52("cut in three")} after`
  const texts = [...whole].flatMap((letter) => writes.read(letter))
  expect(texts).toEqual(["cut in three"])
})

test("a read, what is no base64 of UTF-8 and an empty write put nothing", () => {
  const writes = new ClipboardWrites()
  expect(writes.read("\x1b]52;c;?\x07")).toEqual([])
  expect(writes.read("\x1b]52;c;!!not base64!!\x07")).toEqual([])
  expect(writes.read("\x1b]52;c;\x07")).toEqual([])
  expect(writes.read("\x1b]52;c;/w==\x07")).toEqual([])
  expect(writes.read(osc52("next"))).toEqual(["next"])
})

test("a sequence longer than the limit is dropped whole, and one begun is forgotten over", () => {
  const writes = new ClipboardWrites()
  expect(writes.read("\x1b]52;c;" + "A".repeat(1_500_000))).toEqual([])
  expect(writes.read("AAAA\x07")).toEqual([])
  expect(writes.read("\x1b]52;c;aGk")).toEqual([])
  writes.over()
  expect(writes.read("=\x07")).toEqual([])
})

test("a sequence another ends, as a prompt's colour, CAN or SUB, is dropped and the next one written", () => {
  const writes = new ClipboardWrites()
  expect(writes.read("\x1b]52;c;abc")).toEqual([])
  expect(writes.read(`\x1b[0m$ ${osc52("after")}`)).toEqual(["after"])
  expect(writes.read(`\x1b]52;c;abc\x18${osc52("can")}`)).toEqual(["can"])
  expect(writes.read(`\x1b]52;c;abc\x1a${osc52("sub")}`)).toEqual(["sub"])
})

test("an ST cut between pieces, an ESC that starts the next sequence, and the 8-bit ST end one", () => {
  const writes = new ClipboardWrites()
  const cut = osc52("split", "\x1b\\")
  expect(writes.read(cut.slice(0, -1))).toEqual([])
  expect(writes.read(cut.slice(-1))).toEqual(["split"])
  expect(writes.read("\x1b]52;c;abc\x1b")).toEqual([])
  expect(writes.read(osc52("next").slice(1))).toEqual(["next"])
  expect(writes.read(osc52("eight", "\x9c"))).toEqual(["eight"])
})

test("a sequence over the limit is dropped in one piece as in many", () => {
  const writes = new ClipboardWrites()
  const big = osc52("x".repeat(1_100_000))
  expect(writes.read(big)).toEqual([])
  expect(writes.read(big.slice(0, 700_000))).toEqual([])
  expect(writes.read(big.slice(700_000))).toEqual([])
  expect(writes.read(osc52("small"))).toEqual(["small"])
})
