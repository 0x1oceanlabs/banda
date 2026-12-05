import { expect, test } from "vitest"
import { unescaped } from "./Quote"

test("a quote loses the backslashes Markdown's writer added, but in code", () => {
  expect(unescaped("It costs \\$5 in \\~/dir, a \\* b, 1\\. and \\[x]")).toBe(
    "It costs $5 in ~/dir, a * b, 1. and [x]"
  )
  // A run of code and a fenced block keep theirs.
  expect(unescaped("say `a\\*b` and \\*c")).toBe("say `a\\*b` and *c")
  expect(unescaped("```sh\necho \\$HOME\n```\nthen \\$5")).toBe(
    "```sh\necho \\$HOME\n```\nthen $5"
  )
  // Marks stay marks, and a backslash before a letter stays.
  expect(unescaped("A **bold** word, C:\\dir")).toBe("A **bold** word, C:\\dir")
})
