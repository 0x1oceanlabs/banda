import { expect, test } from "vitest"
import { sidesOf } from "./sides"

type Room = {
  next: boolean
  narrow: boolean
  over: boolean
  sidebar: boolean
  zoomed: boolean
  focused: boolean
}
/** The new window, wide, its sidebar shown and a Pane in focus, but for
 * what `room` says. */
const sides = (room: Partial<Room> = {}) => {
  const r = {
    next: true,
    narrow: false,
    over: false,
    sidebar: true,
    zoomed: false,
    focused: true,
    ...room,
  }
  return sidesOf(r.next, r.narrow, r.over, r.sidebar, r.zoomed, r.focused)
}

test("the new window's list: beside the card where the sidebar is shown, none over a zoom, and narrow one at a time (rows 95 and 97)", () => {
  // Wide: as the sidebar is, and gone while a Pane is over the window.
  expect(sides()).toEqual({
    single: false,
    shown: true,
    across: false,
    slides: false,
  })
  // Hidden, it slides out under the pointer (row 24), but not over a zoom.
  const hidden = sides({ sidebar: false })
  expect(hidden).toMatchObject({ shown: false, slides: true })
  expect(sides({ sidebar: false, zoomed: true }).slides).toBe(false)
  expect(sides({ sidebar: false, narrow: true }).slides).toBe(false)
  expect(sides({ sidebar: false, next: false }).slides).toBe(false)
  expect(sides({ zoomed: true }).shown).toBe(false)
  // Narrow: the card while something has the focus, the list across it
  // when asked for or when nothing has.
  expect(sides({ narrow: true }).shown).toBe(false)
  expect(sides({ narrow: true, over: true })).toEqual({
    single: true,
    shown: true,
    across: true,
    slides: false,
  })
  expect(sides({ narrow: true, sidebar: false, focused: false }).across).toBe(
    true
  )
  // The old window draws its own sidebar.
  expect(sides({ next: false }).shown).toBe(false)
})
