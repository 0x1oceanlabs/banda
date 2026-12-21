// @vitest-environment happy-dom
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, test } from "vitest"
import { useKeyReturn } from "./use-key-return"

afterEach(() => document.body.replaceChildren())

/** Where a field in a Pane's own window would give back the keys. */
function Back({ before }: { before: Element | null }) {
  const returnTo = useKeyReturn()
  return returnTo(before)?.id ?? "none"
}

test("a popup checks its opener at close, and falls back to the live tile (#5043)", () => {
  const tile = document.body.appendChild(document.createElement("section"))
  tile.dataset.tile = tile.id = "tile"
  tile.dataset.focused = "true"
  const bar = document.body.appendChild(document.createElement("div"))
  const button = bar.appendChild(document.createElement("button"))
  button.id = "opener"
  const to = (before: Element | null) =>
    renderToStaticMarkup(<Back before={before} />)

  expect(to(button)).toBe("opener")
  expect(to(document.body)).toBe("tile")
  expect(to(null)).toBe("tile")
  bar.inert = true
  expect(to(button)).toBe("tile")
  bar.inert = false
  bar.hidden = true
  expect(to(button)).toBe("tile")
  bar.hidden = false
  button.disabled = true
  expect(to(button)).toBe("tile")
  button.disabled = false
  expect(to(button)).toBe("opener")
  button.remove()
  expect(to(button)).toBe("tile")
  tile.remove()
  expect(to(button)).toBe("none")
})
