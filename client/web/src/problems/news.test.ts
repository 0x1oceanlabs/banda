import { expect, test } from "vitest"
import type { Problem } from "@banda/contract/problems"
import { toldOf } from "./news"

test("Details, and a click on the notice, open the Problem in this device's settings, whatever Pane is in front (#5286)", () => {
  const problem = {
    fingerprint: "f1",
    source: "engine",
    kind: "Panic",
    message: "it broke",
  } as Problem
  const told = toldOf([problem])
  const details = {
    label: "Details",
    action: "settings.open",
    args: { link: "problems/f1", here: true },
  }
  expect(told.buttons).toContainEqual(details)
  expect(told.open).toEqual(details)
})
