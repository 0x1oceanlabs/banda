// @vitest-environment happy-dom
import { rowsOf } from "@banda/contract/settings"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import { LinesPerCard } from "./rows"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test("Card lines keeps a quick return to two before the first write comes back (#5129)", () => {
  const page = document.createElement("div")
  const root = createRoot(page)
  const set = vi.fn()
  const row = rowsOf("sidebar.toml").find((one) => one.key === "card")!
  try {
    act(() =>
      root.render(
        <LinesPerCard
          row={row}
          setting={{ value: "section", from: { layer: "file" } }}
          set={set}
          reset={vi.fn()}
          control={null}
          refused={[]}
          forget={vi.fn()}
        />
      )
    )
    expect(set).not.toHaveBeenCalled()
    const [one, two] =
      page.querySelectorAll<HTMLButtonElement>('[role="radio"]')
    expect(two!.getAttribute("aria-checked")).toBe("true")
    act(() => one!.click())
    act(() => two!.click())
    expect(set.mock.calls).toEqual([["1"], ["2"]])
  } finally {
    act(() => root.unmount())
  }
})
