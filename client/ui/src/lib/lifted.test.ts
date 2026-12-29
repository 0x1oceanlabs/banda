import { expect, test } from "vitest"
import { heldAt } from "./lifted"

/** A tab 100 wide and 30 tall, at 200, 40. */
const BOX = {
  left: 200,
  top: 40,
  right: 300,
  bottom: 70,
  width: 100,
  height: 30,
} as DOMRect
const press = (clientX: number, clientY: number) => ({
  pointerId: 1,
  clientX,
  clientY,
})

test("a press on the thing holds it where it was pressed, its edges too", () => {
  expect(heldAt(press(210, 50), BOX)).toEqual({ x: 210, y: 50 })
  expect(heldAt(press(300, 70), BOX)).toEqual({ x: 300, y: 70 })
})

test("a press outside the thing, as on its Pane with the mod held, holds its middle, so it rides under the pointer (#4505)", () => {
  expect(heldAt(press(700, 500), BOX)).toEqual({ x: 250, y: 55 })
  expect(heldAt(press(250, 71), BOX)).toEqual({ x: 250, y: 55 })
})
