import { expect, test } from "vitest"

import { drafts, LONGEST, MOST } from "./drafts"
import { fakeNative } from "./testing"

test("a draft is there again in an app started anew, by its Task", () => {
  const native = fakeNative()
  const first = drafts(native)
  first.keep("one/p/agents.task/a", "half a thought")
  first.keep("one/p/agents.task/b", "another")
  const again = drafts(native)
  expect(again.of("one/p/agents.task/a")).toBe("half a thought")
  expect(again.of("one/p/agents.task/b")).toBe("another")
  expect(again.of("one/p/agents.task/c")).toBe("")
})

test("a draft sent or emptied is kept no more", () => {
  const native = fakeNative()
  const kept = drafts(native)
  kept.keep("a", "text")
  kept.keep("a", "")
  expect(drafts(native).of("a")).toBe("")
  expect(native.read("drafts.json")).toBe("[]")
})

test("a file that does not read holds no draft, and is written over", () => {
  for (const held of ["{not json", '{"a":"b"}', '[["a"],[1,2],"x"]']) {
    const native = fakeNative()
    native.write("drafts.json", held)
    const kept = drafts(native)
    expect(kept.of("a")).toBe("")
    kept.keep("a", "now")
    expect(drafts(native).of("a")).toBe("now")
  }
})

test("the file is bounded: the oldest written go first, and a long one is cut", () => {
  const native = fakeNative()
  const kept = drafts(native)
  for (let task = 0; task < MOST + 3; task++) kept.keep(`t${task}`, "x")
  // Written again, the first is the latest and stays.
  kept.keep("t3", "y")
  // Kept again unchanged, as each time the app goes behind, one is too.
  kept.keep("t1", "x")
  kept.keep("more", "z".repeat(LONGEST + 10))
  const again = drafts(native)
  expect(again.of("t0")).toBe("")
  expect(again.of("t4")).toBe("")
  expect(again.of("t3")).toBe("y")
  expect(again.of("t1")).toBe("x")
  expect(again.of("t5")).toBe("")
  expect(again.of("more")).toHaveLength(LONGEST)
  expect(JSON.parse(native.read("drafts.json") ?? "[]")).toHaveLength(MOST)
})

test("a phone that cannot write keeps the draft while the app lives", () => {
  const native = fakeNative()
  native.write = () => {
    throw new Error("disk full")
  }
  const kept = drafts(native)
  kept.keep("a", "text")
  expect(kept.of("a")).toBe("text")
})

test("a draft whose write failed is written with the next one kept, changed or not", () => {
  const native = fakeNative()
  const write = native.write
  native.write = () => {
    throw new Error("disk full")
  }
  const kept = drafts(native)
  kept.keep("a", "text")
  native.write = write
  kept.keep("a", "text")
  expect(drafts(native).of("a")).toBe("text")
})

test("the bounds are the file's: the app holds a long draft whole while it lives", () => {
  const native = fakeNative()
  const kept = drafts(native)
  const long = "z".repeat(LONGEST + 10)
  kept.keep("a", long)
  expect(kept.of("a")).toBe(long)
  expect(drafts(native).of("a")).toHaveLength(LONGEST)
})

test("a phone that forgets its machine keeps no draft", () => {
  const native = fakeNative()
  const kept = drafts(native)
  kept.keep("a", "text")
  kept.clear()
  expect(kept.of("a")).toBe("")
  expect(drafts(native).of("a")).toBe("")
})
