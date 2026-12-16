import type { Mode, Settings } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { modeAsks } from "./ThreadSettings"

const asks = (mode: string) =>
  modeAsks({ mode: mode as Mode, plan: false, options: {} } satisfies Settings)

test("the word of the mode that went into Auto reads as Auto (#3818)", () => {
  expect(asks("accept_edits")).toBe(asks("auto"))
  expect(asks("accept_edits")).not.toBe(asks("supervised"))
})

test("a mode this window does not know reads as the one that asks", () => {
  expect(asks("later_than_this_window")).toBe(asks("supervised"))
})
