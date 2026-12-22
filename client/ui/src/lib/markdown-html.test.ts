import { describe, expect, it } from "vitest"
import { bodyOf } from "./markdown-html"

describe("the HTML in a reply", () => {
  // parse5 before 8.1.1 threw on these 50 bytes, and the reply with it
  // (#5177).
  it("is read whole where a drawing in a table has a table", () => {
    const body = bodyOf("<table><td><svg><select><desc><table></table><td>x")
    expect(JSON.stringify(body)).toContain('"value":"x"')
  })
})
