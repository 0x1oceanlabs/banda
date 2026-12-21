import { expect, test } from "vitest"
import { destinationOf, discussing, openedSide } from "./Outcome"

test("reopening the same Question keeps an in-flight draft, changing the target invalidates it", () => {
  const target = () => destinationOf("work", "side")
  openedSide("work", "side", "task", "first")
  const request = target()
  const message = discussing("work", "side", "task")
  expect(message).toEqual({ discusses: "first" })
  openedSide("work", "side", "task", "first")
  expect(target()).toBe(request)
  openedSide("work", "side", "task", "second")
  expect(target()).not.toBe(request)
  expect(discussing("work", "side", "task")).toEqual({ discusses: "second" })
  expect(message).toEqual({ discusses: "first" })
  expect(discussing("home", "side", "task")).toEqual({})
  expect(discussing("work", "task")).toEqual({})
  // The parent moved. What used to be a side chat stands alone.
  expect(discussing("work", "side", undefined)).toEqual({})
  expect(discussing("work", "side", "another")).toEqual({})
  openedSide("work", "side", "task", "first")
  expect(target()).not.toBe(request)
  openedSide("work", "side", "task")
  expect(discussing("work", "side", "task")).toEqual({})
})
