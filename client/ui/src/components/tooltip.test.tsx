// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test } from "vitest"
import { Button } from "./button"

afterEach(() => document.body.replaceChildren())

test("a Button's title is Banda's tip, not the system's, and names it where nothing else does (#4428)", async () => {
  const host = document.body.appendChild(document.createElement("div"))
  await act(async () =>
    createRoot(host).render(
      <>
        <Button title="Search (Alt+K)">S</Button>
        <Button title="Close" aria-label="Close the Pane">
          ×
        </Button>
        <Button>Plain</Button>
      </>
    )
  )
  const [search, close, plain] = [...host.querySelectorAll("button")]
  expect(host.querySelector("[title]")).toBeNull()
  expect(search!.getAttribute("aria-label")).toBe("Search (Alt+K)")
  expect(close!.getAttribute("aria-label")).toBe("Close the Pane")
  expect(plain!.hasAttribute("aria-label")).toBe(false)
})
