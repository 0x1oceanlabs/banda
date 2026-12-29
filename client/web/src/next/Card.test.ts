import { expect, test } from "vitest"
import { widthOf } from "./Border"
import { AGENT_LEAST } from "../tiling/card"
import { detailsFront } from "./Card"

test("a width the Person gave the Agent's column is drawn between the two sides' leasts", () => {
  expect(widthOf(0.5)).toBe(`clamp(${AGENT_LEAST}rem, 50%, calc(100% - 20rem))`)
  expect(widthOf(0.4174)).toContain(" 41.7%,")
})

test("the Task details are in front only while they are asked for with the focus in their Agent, where the card has a place the Thread drew them in: the focus gone to a Pane shows that Pane (#2742, row 44)", () => {
  expect(detailsFront(true, true, true)).toBe(true)
  // Not asked for: a Task opens on its Pane.
  expect(detailsFront(false, true, true)).toBe(false)
  // The focus in the panel's Pane, by a key or a click: that Pane.
  expect(detailsFront(true, true, false)).toBe(false)
  // No place on screen, or nothing drawn in it, as while the details
  // come back: no blank panel in front of the Pane (#5717).
  expect(detailsFront(true, false, true)).toBe(false)
})
