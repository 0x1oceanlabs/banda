import { beforeEach, expect, test, vi } from "vitest"
import type { Image } from "@banda/contract/agents"

const stored = new Map<string, string>()
beforeEach(() => {
  vi.useFakeTimers()
  stored.clear()
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => stored.get(key) ?? null,
    setItem: (key: string, value: string) => void stored.set(key, value),
    removeItem: (key: string) => void stored.delete(key),
  })
  vi.stubGlobal("window", {
    setTimeout: (...args: Parameters<typeof setTimeout>) => setTimeout(...args),
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  })
})

const image = (id: string) => ({ id, mime: "image/png", size: 1 }) as Image
const imagesIn = (thread: string) =>
  (
    JSON.parse(stored.get("banda.agents.draft-images") ?? "{}") as Record<
      string,
      Image[]
    >
  )[thread]?.map(({ id }) => id)

test("a message put back goes above what is new in the draft, after a blank line, its images after those there; with no words, the draft's text stays as it was (ADR 0105, Q5)", async () => {
  const { putBack } = await import("./drafts")
  stored.set("banda.agents.draft.t1", "and the slow ones first")
  stored.set("banda.agents.draft-images", JSON.stringify({ t1: [image("i1")] }))
  putBack("t1", "run the tests", [image("i1"), image("i2")])
  vi.advanceTimersByTime(300)
  expect(stored.get("banda.agents.draft.t1")).toBe(
    "run the tests\n\nand the slow ones first"
  )
  expect(imagesIn("t1")).toEqual(["i1", "i2"])

  // Images alone: the words stay as they were.
  putBack("t1", "", [image("i3")])
  vi.advanceTimersByTime(300)
  expect(stored.get("banda.agents.draft.t1")).toBe(
    "run the tests\n\nand the slow ones first"
  )
  expect(imagesIn("t1")).toEqual(["i1", "i2", "i3"])

  // Into an empty draft, as it was.
  putBack("t2", "only these")
  vi.advanceTimersByTime(300)
  expect(stored.get("banda.agents.draft.t2")).toBe("only these")
  expect(imagesIn("t2")).toBeUndefined()
})

test("a draft says whether it holds words already, so an App's ask does not write them twice", async () => {
  const { holds } = await import("./drafts")
  stored.set("banda.agents.draft.t3", "fix ci/rust\n\nand mine")
  expect(holds("t3", "fix ci/rust")).toBe(true)
  expect(holds("t3", "fix ci/web")).toBe(false)
})

test("a draft of another machine's Thread is there after a restart, its images too, whether that machine is away or not heard yet; an image goes only where its engine says it has none (#838)", async () => {
  stored.set("banda.agents.draft.t1", "and the slow ones first")
  stored.set("banda.agents.draft-images", JSON.stringify({ t1: [image("i1")] }))
  // The window starts again, its modules read afresh.
  vi.resetModules()
  const { drafted, imageGone } = await import("./drafts")
  const { Refused, Unreachable } = await import("@banda/contract")
  expect(drafted("t1")).toBe(true)
  expect(imagesIn("t1")).toEqual(["i1"])
  // Its machine does not answer: the image stays.
  expect(imageGone(new Unreachable("arc", "arc is away"))).toBe(false)
  expect(
    imageGone(new Refused({ code: "internal", message: "Not now." }))
  ).toBe(false)
  expect(
    imageGone(new Refused({ code: "not_found", message: "No such image." }))
  ).toBe(true)
})

test("a new Thread's draft is kept under the key its Pane keeps once something is written in it, and is there after a restart (#838)", async () => {
  vi.resetModules()
  const { draftKey, drafted, onFirstWrite, putBack } = await import("./drafts")
  const key = draftKey(null, "p1")
  expect(key).toBe("new-p1")
  expect(draftKey("t1", "p1")).toBe("t1")
  const kept = vi.fn()
  const stop = onFirstWrite(key, kept)
  putBack(key, "half a thought")
  putBack(key, "and more")
  expect(kept).toHaveBeenCalledOnce()
  stop()
  vi.advanceTimersByTime(300)
  expect(stored.get("banda.agents.draft.new-p1")).toBe(
    "and more\n\nhalf a thought"
  )

  vi.resetModules()
  const again = await import("./drafts")
  expect(again.drafted("new-p1")).toBe(true)
  expect(drafted("new-p2")).toBe(false)
})

test("what was typed while a new Task's first message went is the Task's own draft as it starts, and so is what still comes under the old key (#4066)", async () => {
  vi.resetModules()
  stored.set("banda.agents.draft-images", JSON.stringify({ t1: [image("i0")] }))
  const { drafted, putBack, starts } = await import("./drafts")
  putBack("new-p1", "run the tests, and the slow ones", [image("i1")])
  stored.set(
    "banda.agents.draft-comments",
    JSON.stringify({ t1: [{ id: "c0" }], "new-p1": [{ id: "c1" }] })
  )
  starts("new-p1", "t1")
  vi.advanceTimersByTime(300)
  expect(stored.get("banda.agents.draft.t1")).toBe(
    "run the tests, and the slow ones"
  )
  expect(stored.has("banda.agents.draft.new-p1")).toBe(false)
  expect(imagesIn("t1")).toEqual(["i0", "i1"])
  expect(imagesIn("new-p1")).toBeUndefined()
  expect(JSON.parse(stored.get("banda.agents.draft-comments")!)).toEqual({
    t1: [{ id: "c0" }, { id: "c1" }],
  })

  // An image whose upload ended after it.
  putBack("new-p1", "", [image("i2")])
  expect(imagesIn("t1")).toEqual(["i0", "i1", "i2"])
  expect(drafted("new-p1")).toBe(false)

  // With nothing typed, the Task has no draft.
  starts("new-p2", "t2")
  expect(drafted("t2")).toBe(false)
})

test("what goes with Tasks says how many, and how many hold a message not sent, so none typed is lost unsaid as their Project is removed (#3970)", async () => {
  vi.resetModules()
  stored.set("banda.agents.draft.t1", "half a thought")
  stored.set("banda.agents.draft-images", JSON.stringify({ t2: [image("i1")] }))
  const { goingWith } = await import("./drafts")
  expect(goingWith([])).toBe("0 Tasks")
  expect(goingWith(["t3"])).toBe("1 Task")
  expect(goingWith(["t1"])).toBe("1 Task with an unsent message")
  expect(goingWith(["t1", "t3", "t4"])).toBe(
    "3 Tasks, one with an unsent message"
  )
  expect(goingWith(["t1", "t2", "t3"])).toBe("3 Tasks, 2 with unsent messages")
  // Written in another window since this one read it, words or an image.
  stored.set("banda.agents.draft.t3", "and one more")
  expect(goingWith(["t3"])).toBe("1 Task with an unsent message")
  stored.set("banda.agents.draft-images", JSON.stringify({ t4: [image("i2")] }))
  expect(goingWith(["t4"])).toBe("1 Task with an unsent message")
})

test("a draft whose storage failed is not lost as another window's are read afresh (#3970)", async () => {
  vi.resetModules()
  const { drafted, goingWith, putBack } = await import("./drafts")
  vi.stubGlobal("localStorage", {
    getItem: () => null,
    setItem: () => {
      throw new Error("Full.")
    },
    removeItem: () => undefined,
  })
  putBack("t1", "half a thought")
  vi.advanceTimersByTime(300)
  expect(goingWith(["t1"])).toBe("1 Task with an unsent message")
  expect(drafted("t1")).toBe(true)
})

test("how a draft went is heard only where its Pane said it goes, and said to the device's other pages else", async () => {
  const { answers, goes } = await import("./drafts")
  const post = vi.spyOn(BroadcastChannel.prototype, "postMessage")
  const how = { is: "stayed", why: "no" } as const
  goes("new-a", { is: "going" })
  answers("new-a", how)
  expect(post).not.toHaveBeenCalled()
  answers("new-b", how)
  expect(post).toHaveBeenCalledWith({ key: "new-b", how })
})
