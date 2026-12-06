import { expect, test } from "vitest"
import { codeOf } from "./code"

const A = "a".repeat(40)
const B = "b".repeat(40)

test("a commit and a compare of commits on GitHub are the Diff's", () => {
  expect(codeOf("https://github.com/o/r/commit/4c69e82")).toEqual({
    kind: "commit",
    sha: "4c69e82",
    subject: "",
    from: "https://github.com/o/r",
  })
  expect(codeOf(`https://github.com/o/r/compare/${A}...${B}`)).toEqual({
    kind: "compare",
    base: A,
    head: B,
    from: "https://github.com/o/r",
  })
})

test("a compare of branches, another host or another page is not", () => {
  expect(codeOf("https://github.com/o/r/compare/main...feature")).toBeNull()
  expect(codeOf(`https://gitlab.com/o/r/commit/${A}`)).toBeNull()
  expect(codeOf("https://github.com/o/r/pull/7")).toBeNull()
  expect(codeOf(`https://github.com/o/r/compare/${A}..${B}`)).toBeNull()
})
