import { expect, it } from "@effect/vitest"
import { startedWords } from "./problems"

it("the log says how long the window took to draw its workspaces, from Banda's start", () => {
  expect(startedWords(10_470, 11_040, 10_000)).toBe(
    "banda: the window drew its workspaces 1.04 s after Banda started; its page began at 0.47 s"
  )
})
