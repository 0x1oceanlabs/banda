import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { Kbd } from "./kbd"

test("the plain search hint keeps its markup and a regular key keeps its cap (#5062)", () => {
  expect(renderToStaticMarkup(<Kbd plain>/</Kbd>)).toBe(
    '<kbd class="text-small">/</kbd>'
  )
  const cap = renderToStaticMarkup(<Kbd>Esc</Kbd>)
  expect(cap).toContain('data-slot="kbd"')
  expect(cap).toContain("rounded-small")
  expect(cap).toContain(">Esc</kbd>")
})
