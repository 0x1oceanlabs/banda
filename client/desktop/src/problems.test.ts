import { vi } from "vitest"
vi.mock("electron", () => ({}))
import { expect, it } from "@effect/vitest"
import { startedWords } from "./problems"

it("the log says how long the window took to draw its workspaces, the first page from Banda's start too", () => {
  expect(startedWords(570, 1040)).toBe(
    "banda: the window drew its workspaces 0.57 s after its page began, 1.04 s after Banda started"
  )
  expect(startedWords(570, null)).toBe(
    "banda: the window drew its workspaces 0.57 s after its page began"
  )
})
