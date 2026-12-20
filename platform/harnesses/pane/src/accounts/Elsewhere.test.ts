import { expect, test } from "vitest"
import { machinesWords } from "./Elsewhere"

test("an account's line says where else its login is, and where not", () => {
  const of = (on: string[], not_on: string[]) =>
    machinesWords({ account: "c1", on, not_on })
  expect(of(["arc", "m1pro"], ["devbox"])).toBe(
    "Also on arc, m1pro · not on devbox"
  )
  expect(of(["arc"], [])).toBe("Also on arc")
  expect(of([], ["devbox"])).toBe("Not on devbox")
  // Alone, or with no login of a plan: no line.
  expect(of([], [])).toBeUndefined()
  expect(machinesWords(undefined)).toBeUndefined()
})
