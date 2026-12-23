import { expect, test } from "vitest"
import {
  destinationOf,
  discussing,
  discussionTurns,
  followDiscussions,
  openedSide,
  postedDiscussion,
  queuedDiscussion,
  returnedDiscussion,
  switching,
} from "./Outcome"
import { event, person } from "../testing"
import type { Item } from "@banda/contract/agents"
import type { Wait } from "@banda/core/react"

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

test("the first Send when back gets its turn from its own posted message", () => {
  const project = "remote"
  const thread = "offline"
  openedSide(project, thread, "t", "q")
  const received = () => discussionTurns(destinationOf(project, thread))
  const post = (command: string, turn: string) =>
    postedDiscussion(project, {
      ...event(
        "message.posted",
        { item: "m", turn, text: "Why?", images: [] },
        { author: person, subject: thread }
      ),
      source: { by: "call", command },
    })
  const target = destinationOf(project, thread)!
  queuedDiscussion(target, "queued", 10)
  queuedDiscussion(target, "cancelled", 10)
  returnedDiscussion({
    project,
    item: thread,
    call: { command: "cancelled" },
  } as Wait)
  post("elsewhere", "other")
  post("cancelled", "other")
  expect(received()).toBeUndefined()
  post("queued", "first")
  expect(received()).toEqual(new Set(["first"]))
  queuedDiscussion(target, "late", 12)
  openedSide(project, thread, "t", "second")
  post("late", "late-turn")
  expect(received()).toBeUndefined()
})

test("a switch with a draft waits for the source and preserves the old address if the proposed card closes", () => {
  const project = "away"
  openedSide(project, "s2", "t", "a")
  const first = destinationOf(project, "s2")
  openedSide(project, "s2", "t", "b", true)
  expect(switching(project, "s2")).toBe(true)
  expect(destinationOf(project, "s2")).toBe(first)
  const items = [
    { id: "a", body: { kind: "question", state: "open" } },
  ] as Item[]
  const stop = followDiscussions(project, "t", { items })
  expect(switching(project, "s2")).toBe(false)
  expect(destinationOf(project, "s2")).toBe(first)
  openedSide(project, "s2", "t", "b", true)
  expect(switching(project, "s2")).toBe(false)
  expect(destinationOf(project, "s2")).toBe(first)
  stop()
})

test("closing the original card while switching never confirms the new one", () => {
  const project = "here"
  openedSide(project, "s3", "t", "a")
  const first = destinationOf(project, "s3")
  openedSide(project, "s3", "t", "b", true)
  const items = [
    { id: "b", body: { kind: "question", state: "open" } },
  ] as Item[]
  const stop = followDiscussions(project, "t", { items })
  expect(switching(project, "s3")).toBe(true)
  expect(destinationOf(project, "s3")).not.toBe(first)
  expect(discussing(project, "s3", "t")).toEqual({})
  openedSide(project, "s3", "t", "b")
  expect(switching(project, "s3")).toBe(false)
  expect(discussing(project, "s3", "t")).toEqual({ discusses: "b" })
  stop()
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
