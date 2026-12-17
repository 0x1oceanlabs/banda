import { expect, test } from "vitest"
import { arcNamed } from "./new-arc"

test("an Arc is named by the Project it hears, cut where an engine would not take it", () => {
  expect(arcNamed({ name: "banda" })).toBe("banda arc")
  const long = arcNamed({ name: "я".repeat(300) })
  expect([...long]).toHaveLength(120)
  expect(long.endsWith(" arc")).toBe(true)
})
