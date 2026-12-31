/** What a Thread's composer is asked to start, till it takes it. */
import { expect, test } from "vitest"
import { draftAfter } from "./ask-about"

test("messages that wait for a composer not ready yet are all kept, the same one once", () => {
  const first = draftAfter(undefined, "first")
  expect(first).toEqual({ draft: "first" })
  expect(draftAfter(first, "first")).toEqual(first)
  expect(draftAfter(first, "second")).toEqual({ draft: "first\nsecond" })
  expect(draftAfter({ quote: "q" }, "first")).toEqual(first)
})
