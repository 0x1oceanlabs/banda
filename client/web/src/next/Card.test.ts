import { readFileSync } from "node:fs"
import { expect, test } from "vitest"
import { widthOf } from "./Border"
import { AGENT_LEAST } from "../tiling/card"
import { detailsFront } from "./Card"

test("the card's least for the Agent's column is the theme's, `--agent-width`'s", () => {
  const css = readFileSync(
    new URL("../../../ui/src/styles/theme.css", import.meta.url),
    "utf8"
  )
  expect(css).toContain(`--agent-width: clamp(${AGENT_LEAST}rem,`)
})

test("a width the Person gave the Agent's column is drawn between the two sides' leasts", () => {
  expect(widthOf(0.5, AGENT_LEAST, 20)).toBe(
    `clamp(${AGENT_LEAST}rem, 50%, calc(100% - 20rem))`
  )
  expect(widthOf(0.4174, AGENT_LEAST, 20)).toContain(" 41.7%,")
})

test("the Task details are in front only while they are asked for with the focus in the Agent beside the panel: the focus gone to a Pane shows that Pane (#2742, row 44)", () => {
  expect(detailsFront(true, true, true)).toBe(true)
  // Not asked for: a Task opens on its Pane.
  expect(detailsFront(false, true, true)).toBe(false)
  // The focus in the panel's Pane, by a key or a click: that Pane.
  expect(detailsFront(true, true, false)).toBe(false)
  // No panel beside the Agent: no place to be in front of.
  expect(detailsFront(true, false, true)).toBe(false)
})
