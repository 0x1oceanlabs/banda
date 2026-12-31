import { expect, test } from "vitest"
import { roomAfter } from "./keep-widths"

test("a row gets narrower by the tab closed, and no wider than it shows (#5851)", () => {
  // Four tabs of 112 with gaps of 4 and 8 at each end.
  const full = { shown: 476, whole: 476 }
  expect(roomAfter(full, 116)).toBe(360)
  // The last one's room goes to the others.
  expect(roomAfter(full, 0)).toBe(476)
  // A row that scrolls has what it shows, until what is left is less.
  expect(roomAfter({ shown: 476, whole: 940 }, 116)).toBe(476)
  expect(roomAfter({ shown: 476, whole: 500 }, 116)).toBe(384)
})
