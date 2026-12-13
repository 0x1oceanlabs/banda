import { readFileSync } from "node:fs"
import { expect, test } from "vitest"
import { AGENT_LEAST } from "./Card"

test("the card's least for the Agent's column is the theme's, `--agent-width`'s", () => {
  const css = readFileSync(
    new URL("../../../ui/src/styles/theme.css", import.meta.url),
    "utf8"
  )
  expect(css).toContain(`--agent-width: clamp(${AGENT_LEAST}rem,`)
})
