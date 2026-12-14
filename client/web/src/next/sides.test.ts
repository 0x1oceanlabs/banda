import { expect, test } from "vitest"
import { sidesOf } from "./sides"

test("the new window's list: beside the card where the sidebar is shown, none over a zoom, and narrow one at a time (rows 95 and 97)", () => {
  // Wide: as the sidebar is, and gone while a Pane is over the window.
  expect(sidesOf(true, false, false, true, false, true)).toEqual({
    single: false,
    shown: true,
    across: false,
  })
  expect(sidesOf(true, false, false, true, true, true).shown).toBe(false)
  // Narrow: the card while something has the focus, the list across it
  // when asked for or when nothing has.
  expect(sidesOf(true, true, false, true, false, true).shown).toBe(false)
  expect(sidesOf(true, true, true, true, false, true)).toEqual({
    single: true,
    shown: true,
    across: true,
  })
  expect(sidesOf(true, true, false, false, false, false).across).toBe(true)
  // The old window draws its own sidebar.
  expect(sidesOf(false, false, false, true, false, true).shown).toBe(false)
})
