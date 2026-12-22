import { expect, test } from "vitest"
import { protectionWords } from "./protection"

test("the step still to take is told, one taken only asks for the restart, and none offers nothing", () => {
  const needed = protectionWords({ state: "needed", line: "banda …" })
  expect(needed).toEqual({
    says: "A web page that attacks it could reach your files.",
    how: "Run this once. It asks for your password in a terminal. Then quit Banda and open it again.",
  })
  // Where the row cannot run it, the Person does, in Banda.
  expect(
    protectionWords({ state: "needed", line: "banda …" }, "person").how
  ).toBe(
    "Run this once in a terminal in Banda. It asks for your password. Then quit Banda and open it again."
  )
  // An older engine's `banda` may not know the step: it goes first.
  expect(
    protectionWords({ state: "needed", line: "banda …" }, "older").how
  ).toBe("Quit Banda and open it again.")
  const taken = protectionWords({ state: "taken", line: "banda …", at: 1 })
  expect(taken.says).toBe(
    "It is allowed now: quit Banda and open it again to turn it on."
  )
  expect(taken.how).toBeUndefined()
  const none = protectionWords({ state: "none" })
  expect(none.says).toBe(needed.says)
  expect(none.how).toBe("Banda has no way to turn it on here.")
})
