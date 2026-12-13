import { readFileSync } from "node:fs"
import { expect, test } from "vitest"
import { widthOf } from "./Border"
import { AGENT_LEAST } from "./Card"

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
