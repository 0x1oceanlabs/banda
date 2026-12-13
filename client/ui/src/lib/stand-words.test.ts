import { expect, test } from "vitest"
import type { Listed } from "../pane"
import { callWordOf, headOf } from "./stand-words"

const thing = (more: Partial<Listed> = {}): Listed => ({
  id: "t",
  title: "t",
  mark: "rest",
  changed: 1,
  pane: { kind: "agents.task", args: {} },
  ...more,
})

test("a call has its word, a held message's Question its own, and what calls no one none", () => {
  expect(callWordOf(thing({ mark: "asking" }), 100)).toBe("Asks")
  expect(callWordOf(thing({ mark: "asking", heldMessage: true }), 100)).toBe(
    "Held"
  )
  expect(callWordOf(thing({ mark: "done" }), 100)).toBe("Done")
  expect(callWordOf(thing({ mark: "failed" }), 100)).toBe("Failed")
  expect(callWordOf(thing({ later: { at: 0, until: 10 } }), 100)).toBe("Woke")
  expect(callWordOf(thing(), 100)).toBeUndefined()
  expect(callWordOf(thing({ mark: "working" }), 100)).toBeUndefined()
})

test("a Pane's head says how its Thread stands and since when only where it calls or is open: its card's word and its card's moment", () => {
  // Done, unseen: since it changed.
  expect(headOf(thing({ mark: "done", changed: 40 }), 100)).toEqual({
    word: "Done",
    since: 40,
  })
  // Open and seen: since it changed, or since its Person woke it.
  expect(headOf(thing({ changed: 40 }), 100)).toEqual({
    word: "Open",
    since: 40,
  })
  expect(
    headOf(
      thing({ changed: 40, later: { at: 0, woke: { at: 60, by: "woken" } } }),
      100
    )?.since
  ).toBe(60)
  // Woke by its time: since it woke, the later of the two.
  expect(
    headOf(thing({ changed: 5, later: { at: 0, until: 10 } }), 100)
  ).toEqual({ word: "Woke", since: 10 })
  // Its turn by its engine's word with no call to name: its place's word,
  // never its Mark's tooltip.
  expect(
    headOf(thing({ stands: { stand: "turn" } as Listed["stands"] }), 100)?.word
  ).toBe("Your turn")
  // At work the chat's end says it; put off or archived, its Mark does.
  expect(headOf(thing({ mark: "working", began: 40 }), 100)).toBeUndefined()
  expect(
    headOf(thing({ mark: "done", later: { at: 0, until: 1e3 } }), 100)
  ).toBeUndefined()
  expect(headOf(thing({ archived: true }), 100)).toBeUndefined()
})
