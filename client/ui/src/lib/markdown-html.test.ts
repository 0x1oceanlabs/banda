import { expect, test } from "vitest"
import { bodyOf } from "./markdown-html"

// parse5 before 8.1.1 threw on these 50 bytes (#5177).
test("a table inside an SVG inside a table is still read", () => {
  const body = bodyOf("<table><td><svg><select><desc><table></table><td>x")
  expect(JSON.stringify(body)).toContain('"value":"x"')
})
