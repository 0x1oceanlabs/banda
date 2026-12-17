import { expect, test } from "vitest"
import { firstLine, namesSubagent, planTitle } from "./messageText"

test("a plan's title is its first line without markdown's marks", () => {
  expect(planTitle("\n# Fix the **login** bug\n\n1. Read")).toBe(
    "Fix the login bug"
  )
  expect(planTitle("- Read the notes")).toBe("Read the notes")
  expect(planTitle("2. Rename *old_name* in `card.ts`")).toBe(
    "Rename old_name in card.ts"
  )
  expect(planTitle("   ")).toBe("")
})

test("a report's first line loses the markup that starts it", () => {
  expect(firstLine("\n\n# Summary\nmore")).toBe("Summary")
  expect(firstLine("- **one** `two`")).toBe("one two")
  expect(firstLine("1. First")).toBe("First")
  expect(firstLine("   ")).toBeUndefined()
  expect(firstLine(undefined)).toBeUndefined()
})

test("words name a sub-agent only as the composer writes one", () => {
  expect(namesSubagent("(about sub-agent 'Reviewer') skip card.ts")).toBe(true)
  expect(namesSubagent("about sub-agent Reviewer")).toBe(false)
})
