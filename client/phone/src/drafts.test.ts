import { expect, test } from "vitest"

import { drafts, LONGEST, MOST } from "./drafts"
import { owner } from "./pairing"
import { fakeNative } from "./testing"

test("a draft is there again in an app started anew, by its Task", () => {
  const native = fakeNative()
  const first = drafts(native, "one")
  first.keep("one/p/agents.task/a", "half a thought")
  first.keep("one/p/agents.task/b", "another")
  const again = drafts(native, "one")
  expect(again.of("one/p/agents.task/a")).toBe("half a thought")
  expect(again.of("one/p/agents.task/b")).toBe("another")
  expect(again.of("one/p/agents.task/c")).toBe("")
})

test("a draft sent or emptied is kept no more", () => {
  const native = fakeNative()
  const kept = drafts(native, "one")
  kept.keep("a", "text")
  kept.keep("a", "")
  expect(drafts(native, "one").of("a")).toBe("")
  expect(native.read("drafts-one.json")).toBe("[]")
})

test("a file that does not read holds no draft, and is written over", () => {
  for (const held of ["{not json", '{"a":"b"}', '[["a"],[1,2],"x"]']) {
    const native = fakeNative()
    native.write("drafts-one.json", held)
    const kept = drafts(native, "one")
    expect(kept.of("a")).toBe("")
    kept.keep("a", "now")
    expect(drafts(native, "one").of("a")).toBe("now")
  }
})

test("the file is bounded: the oldest written go first, and a long one is cut", () => {
  const native = fakeNative()
  const kept = drafts(native, "one")
  for (let task = 0; task < MOST + 3; task++) kept.keep(`t${task}`, "x")
  // Written again, the first is the latest and stays.
  kept.keep("t3", "y")
  // Kept again unchanged, as each time the app goes behind, one is too.
  kept.keep("t1", "x")
  kept.keep("more", "z".repeat(LONGEST + 10))
  const again = drafts(native, "one")
  expect(again.of("t0")).toBe("")
  expect(again.of("t4")).toBe("")
  expect(again.of("t3")).toBe("y")
  expect(again.of("t1")).toBe("x")
  expect(again.of("t5")).toBe("")
  expect(again.of("more")).toHaveLength(LONGEST)
  expect(JSON.parse(native.read("drafts-one.json") ?? "[]")).toHaveLength(MOST)
})

test("a phone that cannot write keeps the draft while the app lives", () => {
  const native = fakeNative()
  native.write = () => {
    throw new Error("disk full")
  }
  const kept = drafts(native, "one")
  kept.keep("a", "text")
  expect(kept.of("a")).toBe("text")
})

test("a draft whose write failed is written with the next one kept, changed or not", () => {
  const native = fakeNative()
  const write = native.write
  native.write = () => {
    throw new Error("disk full")
  }
  const kept = drafts(native, "one")
  kept.keep("a", "text")
  native.write = write
  kept.keep("a", "text")
  expect(drafts(native, "one").of("a")).toBe("text")
})

test("the bounds are the file's: the app holds a long draft whole while it lives", () => {
  const native = fakeNative()
  const kept = drafts(native, "one")
  const long = "z".repeat(LONGEST + 10)
  kept.keep("a", long)
  expect(kept.of("a")).toBe(long)
  expect(drafts(native, "one").of("a")).toHaveLength(LONGEST)
})

test.each([true, false])(
  "another invitation for the same device keeps even what did not fit on disk (legacy: %s)",
  (legacy) => {
    const native = fakeNative()
    const current = drafts(native, "one", legacy)
    current.keep("oldest", "keep me")
    for (let i = 1; i < MOST; i++) current.keep(String(i), "x")
    const long = "x".repeat(LONGEST + 1)
    current.keep("new", long)
    current.save()
    const again = current.afterPair("one")
    expect(again.of("oldest")).toBe("keep me")
    expect(again.of("new")).toBe(long)
    again.keep("new", "edited after pairing")
    expect(drafts(native, "one").of("new")).toBe("edited after pairing")
    if (legacy) expect(native.read("drafts.json")).not.toContain("edited")
  }
)

test("another pairing cannot see an old Task or the new Task draft", () => {
  const native = fakeNative()
  native.write("drafts.json", JSON.stringify([["a", "from an older build"]]))
  const old = drafts(native, "one", true)
  expect(old.of("a")).toBe("from an older build")
  old.save()
  const other = old.afterPair("two")
  expect(other.of("a")).toBe("")
  other.keep("a", "second")
  drafts(native, "one").keep("new", "first")
  expect(drafts(native, "two").of("new")).toBe("")
  expect(drafts(native, "one").of("a")).toBe("from an older build")
  expect(drafts(native, "one").of("new")).toBe("first")
  expect(drafts(native, "two").of("a")).toBe("second")
})

test("after a cancellation the next attempt saves the updated original", () => {
  const native = fakeNative()
  const original = drafts(native, "one", true)
  original.keep("a", "old")
  original.save()
  original.keep("a", "new")
  original.save()
  expect(drafts(native, "one").of("a")).toBe("new")
  expect(drafts(native, "two").of("a")).toBe("")
})

test("two devices admitted on the same machine never share a draft", () => {
  const native = fakeNative()
  const paired = { hostKey: "same", address: "same", device: "a" }
  drafts(native, owner(paired)).keep("new", "just for me")
  expect(drafts(native, owner({ ...paired, device: "b" })).of("new")).toBe("")
})

test("a legacy file without a known owner stays apart from a new pairing", () => {
  const native = fakeNative()
  native.write("drafts.json", JSON.stringify([["new", "private"]]))
  expect(drafts(native, "another").of("new")).toBe("")
  expect(native.read("drafts.json")).toContain("private")
})

test("an unsaved edit is retried before switching and blocks it while the disk is full", () => {
  for (const legacy of [false, true]) {
    const native = fakeNative()
    const first = drafts(native, "one", legacy)
    first.keep("new", "before")
    const write = native.write
    native.write = () => {
      throw new Error("full")
    }
    first.keep("new", "latest")
    expect(() => first.save()).toThrow("full")
    expect(first.of("new")).toBe("latest")
    native.write = write
    first.save()
    expect(drafts(native, "one").of("new")).toBe("latest")
    expect(drafts(native, "two").of("new")).toBe("")
  }
})
