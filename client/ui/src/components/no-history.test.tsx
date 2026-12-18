// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { NoHistory } from "./no-history"

afterEach(() => document.body.replaceChildren())

/** `NoHistory` drawn with `props`, as a line or as a Pane's blank. */
function drawn(props: Parameters<typeof NoHistory>[0]) {
  const at = document.createElement("div")
  document.body.append(at)
  const root = createRoot(at)
  act(() => root.render(<NoHistory {...props} />))
  const button = () => at.querySelector("button")
  return { at, button }
}

const SAYS = "No history: Git is not installed."

// It says the engine's words, and its Set up opens Agent setup (#3361).
test.each([false, true])("says the engine's words, blank: %s", (blank) => {
  const onSetUp = vi.fn()
  const { at, button } = drawn({ says: SAYS, onSetUp, blank })
  expect(at.textContent).toContain(SAYS)
  expect(button()?.textContent).toBe("Set up")
  act(() => button()!.click())
  expect(onSetUp).toHaveBeenCalledOnce()
})

// Where nothing can set it up, it only says so.
test("offers no Set up where nothing runs it", () => {
  const { at, button } = drawn({ says: SAYS })
  expect(at.textContent).toBe(SAYS)
  expect(button()).toBeNull()
})
