// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test } from "vitest"
import { Markdown } from "./markdown"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
let root: ReturnType<typeof createRoot> | undefined
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
})
afterEach(() => {
  act(() => root?.unmount())
  document.body.replaceChildren()
})

async function drawn(text: string, message = false) {
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  await act(async () =>
    root!.render(<Markdown message={message}>{text}</Markdown>)
  )
  return host
}

/** The formulas of `text`, by their TeX. */
const formulas = async (text: string) =>
  [...(await drawn(text)).querySelectorAll("annotation")].map(
    (one) => one.textContent
  )

test.each([
  "Run $(echo no) $HOME here",
  "$HOME and $PATH",
  "It costs $5, not $10.",
  "$5,$10",
  "From $HOME/a:$PATH to $a/$b",
  "US$5 or CA$7",
  "$5 and 10$",
  "$(pwd)$b and $foo$bar",
  "cp $src/$file $dest/$1",
  'echo "$a" "$b"; $x.$y',
  "$5 a day, 10$ b",
  "kill $$ and $x",
  "echo $$ > $PIDFILE",
  "A lone $ and $5\non two $ lines",
])("%j has no formula, and keeps its words", async (text) => {
  const host = await drawn(text)
  expect(host.querySelector(".katex")).toBeNull()
  expect(host.textContent!.trim()).toBe(text)
})

test.each([
  ["Let $x^2$ be", ["x^2"]],
  ["the $n$th, ($a + b$), and $f$.", ["n", "a + b", "f"]],
  ["It costs $5 at $n$", ["n"]],
  ["the $(n+1)$th and $ij$th, $xy$($z$)", ["(n+1)", "ij", "xy", "z"]],
  [
    "_$x$_, H$_2$O, 90$^\\circ$C, $k$NN, $f$(x)",
    ["x", "_2", "^\\circ", "k", "f"],
  ],
  ["$\\text{a`b}$ and $\\alpha$2", ["\\text{a`b}", "\\alpha"]],
  ["$$x$$ and $y$", ["x", "y"]],
  ["$$\nx = 1\n$$", ["x = 1"]],
])("%j has its formulas", async (text, tex) => {
  expect(await formulas(text)).toEqual(tex)
})

test("what follows a plain dollar is read as Markdown", async () => {
  const host = await drawn("It costs $5 for `a$b` and **$10**")
  expect(host.querySelector('[data-streamdown="strong"]')?.textContent).toBe(
    "$10"
  )
  expect(host.textContent).toContain("a$b")
  expect(host.querySelector(".katex")).toBeNull()
})

test("a dollar after an escaped one is a plain one too", async () => {
  const host = await drawn("\\$$HOME and $PATH")
  expect(host.textContent!.trim()).toBe("$$HOME and $PATH")
})

test("a message draws its formulas", async () => {
  const host = await drawn("A $x$ b\nand\n\n$$\ny\n$$", true)
  expect(host.querySelectorAll(".katex")).toHaveLength(2)
})

test("a message keeps its lines, and its lists and code as they are", async () => {
  const text = "One\n**two**\nthree\n\n- a\n- b\n\n```sh\nls\npwd\n```"
  expect((await drawn(text)).querySelectorAll("br")).toHaveLength(0)
  act(() => root!.unmount())
  const host = await drawn(text, true)
  expect(host.querySelectorAll("p br")).toHaveLength(2)
  expect(host.querySelectorAll("br")).toHaveLength(2)
  expect(host.querySelectorAll("li")).toHaveLength(2)
})
