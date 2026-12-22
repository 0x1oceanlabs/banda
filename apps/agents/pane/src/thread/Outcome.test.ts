import { expect, test } from "vitest"
import {
  destinationOf,
  discussing,
  followDiscussions,
  openedSide,
} from "./Outcome"
import type { Item } from "@banda/contract/agents"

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

test("a travelling tab never reuses a Question from the Project it left", () => {
  openedSide("work", "moving", "task", "old")
  const old = destinationOf("work", "moving")
  openedSide("home", "moving", "task")
  expect(destinationOf("work", "moving")).toBeUndefined()
  expect(discussing("home", "moving", "task")).toEqual({})
  openedSide("work", "moving", "task")
  expect(destinationOf("work", "moving")).not.toBe(old)
  expect(discussing("work", "moving", "task")).toEqual({})
})

test("the Task releases a closed selection without redirecting the draft or changing a queued message", () => {
  const card = (state: "open" | "closed" | "answered") =>
    ({ id: "q", body: { kind: "question", state } }) as Item
  const send = () => discussing("p", "s", "t")
  openedSide("p", "s", "t", "q")
  const queued = send()
  followDiscussions("p", "t", { items: [], earlier: "earlier" })()
  followDiscussions("p", "t", { items: [card("open")] })()
  followDiscussions("other", "t", { items: [] })()
  followDiscussions("p", "other", { items: [] })()
  expect(send()).toEqual({ discusses: "q" })
  for (const items of [[card("closed")], [card("answered")], []]) {
    openedSide("p", "s", "t", "q")
    const stop = followDiscussions("p", "t", { items })
    expect(destinationOf("p", "s")).toBeUndefined()
    expect(send()).toEqual({})
    // agents.side_chat can also finish after the Question has gone.
    openedSide("p", "s", "t", "q")
    expect(send()).toEqual({})
    stop()
    openedSide("p", "s", "t", "q")
    expect(send()).toEqual({ discusses: "q" })
  }
  expect(queued).toEqual({ discusses: "q" })
})
