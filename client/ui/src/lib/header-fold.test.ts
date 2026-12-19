import { expect, test } from "vitest"
import { foldOf, UNFOLDED } from "./header-fold"

test("a header folds its Pane's buttons only where it runs past its width with them (#4524)", () => {
  expect(foldOf(UNFOLDED, { width: 400, holds: 400, own: 180 })).toBe(UNFOLDED)
  expect(foldOf(UNFOLDED, { width: 400, holds: 400.4, own: 180 })).toBe(
    UNFOLDED
  )
  expect(foldOf(UNFOLDED, { width: 245, holds: 330, own: 180 })).toEqual({
    folded: true,
    rest: 150,
  })
  // A Pane with no buttons of its own has nothing to fold.
  expect(foldOf(UNFOLDED, { width: 245, holds: 330, own: 0 })).toBe(UNFOLDED)
})

test("folded, they come back once the width holds the rest and them again", () => {
  const folded = { folded: true as const, rest: 150 }
  expect(foldOf(folded, { width: 300, holds: 300, own: 180 })).toBe(folded)
  expect(foldOf(folded, { width: 330, holds: 330, own: 180 })).toBe(UNFOLDED)
  // A Pane that took its buttons away unfolds.
  expect(foldOf(folded, { width: 245, holds: 245, own: 0 })).toBe(UNFOLDED)
})
