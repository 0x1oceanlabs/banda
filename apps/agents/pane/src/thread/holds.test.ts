import { expect, test } from "vitest"
import { holdsOf } from "./holds"

/** arc, live, whose engine is not open yet. */
const at = {
  key: "arc",
  shown: {
    name: "arc",
    named: { name: "arc", icon: "server" },
    state: {
      name: "arc",
      ssh: "arc",
      state: "live" as const,
      build: null,
      version: null,
      own: { build: null, version: null },
    },
    projects: [],
  },
}
const now = { noProject: false, closed: false, waits: true }

test("Send is not held where the message waits for its machine, and is where nothing waits, as a new Thread's or a place's (#5363)", () => {
  expect(holdsOf(at, "connecting", now).holds).toBeUndefined()
  const { held, holds } = holdsOf(at, "connecting", { ...now, waits: false })
  expect(held).toMatch(/^Connecting to .*…$/)
  expect(holds).toBe(held)
})

test("a closed Task holds it whatever its machine does, and a new Arc till it hears a Project", () => {
  const free = { ...now, waits: false }
  expect(holdsOf(at, "connecting", { ...now, closed: true }).holds).toBe(
    "Reopen this Task to write in it."
  )
  expect(holdsOf(undefined, "open", { ...free, noProject: true }).holds).toBe(
    "Choose the Project it hears first"
  )
  expect(holdsOf(at, "open", free)).toEqual({})
})
