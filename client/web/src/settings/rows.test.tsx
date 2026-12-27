// @vitest-environment happy-dom
import { rowsOf } from "@banda/contract/settings"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import { LinesPerCard } from "./rows"
import { Lines } from "./SettingRow"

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

test("what stands under a text of many lines is of the text in it now, too long or not", () => {
  const page = document.createElement("div")
  const root = createRoot(page)
  const under = vi.fn(() => null)
  const type = (text: string) => {
    const field = page.querySelector("textarea")!
    const props = Object.getOwnPropertyDescriptor(
      HTMLTextAreaElement.prototype,
      "value"
    )!
    act(() => {
      props.set!.call(field, text)
      field.dispatchEvent(new Event("input", { bubbles: true }))
    })
  }
  try {
    act(() =>
      root.render(
        <Lines
          label="Words"
          shown="came"
          most={5}
          onCommit={vi.fn()}
          under={under}
        />
      )
    )
    expect(under).toHaveBeenLastCalledWith("came", false)
    type("mine")
    expect(under).toHaveBeenLastCalledWith("mine", false)
    type("longer")
    expect(under).toHaveBeenLastCalledWith("longer", true)
  } finally {
    act(() => root.unmount())
  }
})
