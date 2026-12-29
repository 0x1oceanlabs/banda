import type { AsidePlace } from "@banda/ui/components/pane-header"
import { expect, test } from "vitest"
import { placeOf } from "./Details"

const place = (more: Partial<AsidePlace> = {}): AsidePlace => ({
  element: {} as HTMLElement,
  panel: true,
  front: false,
  ask: () => true,
  switches: () => {},
  ...more,
})

test("with no place given, the Thread keeps its card itself, wide or not, as ever", () => {
  expect(placeOf(null, true)).toBeNull()
  expect(placeOf(null, false)).toBeNull()
})

test("a place on screen takes the card, however wide the Thread: it is drawn there alone, and its button asks the place (#2742, row 44)", () => {
  const given = place()
  expect(placeOf(given, true)).toBe(given)
  expect(placeOf(given, false)).toBe(given)
})

test("a place not on screen, as the side panel hidden, takes the card only where the Thread has no room beside its messages: its button then asks the frame for the place", () => {
  const hidden = place({ element: null, panel: false })
  // Wide, the card stands beside the messages, as with no place.
  expect(placeOf(hidden, true)).toBeNull()
  expect(placeOf(hidden, false)).toBe(hidden)
})
