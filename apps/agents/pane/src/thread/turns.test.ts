import type { TurnView } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { NOTHING, withTurns } from "./turns"

/** A turn by its ID, which says when it was made, and its place. */
const turn = (id: string, place?: number): TurnView => ({
  id,
  message: `of ${id}`,
  state: "done",
  place,
  by_person: true,
  can: NOTHING,
})

const ids = (turns: TurnView[]) => turns.map(({ id }) => id).join(" ")

test("a page's turns join where their engine says they stand, one tried again before those that waited then (#5462)", () => {
  // u1 failed as u2 and u3 waited, and u4, its retry, ran before them.
  const held = [turn("u2", 5), turn("u3", 6)]
  const page = [turn("u1", 1), turn("u4", 4)]
  expect(ids(withTurns(held, page))).toBe("u1 u4 u2 u3")
  // One that came since has no place, and was made last.
  const since = [...held, turn("u5")]
  const joined = withTurns(since, page)
  expect(ids(joined)).toBe("u1 u4 u2 u3 u5")
  // The Task's first is held from the start, and the page between brings
  // one of another machine's clock.
  const first = [turn("u0", 0), ...held]
  expect(ids(withTurns(first, [turn("u9", 3)]))).toBe("u0 u9 u2 u3")
  expect(withTurns(joined, page)).toBe(joined)
})

test("a turn with no place joins by its ID, as of an engine from before, or one held as it was updated", () => {
  const held = [turn("u0"), turn("u3"), turn("u4")]
  expect(ids(withTurns(held, [turn("u1")]))).toBe("u0 u1 u3 u4")
  expect(ids(withTurns(held, [turn("u1", 1), turn("u2", 2)]))).toBe(
    "u0 u1 u2 u3 u4"
  )
})
