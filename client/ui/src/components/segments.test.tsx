// @vitest-environment happy-dom
import { act, useState } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test } from "vitest"
import { Segment, Segments } from "./segments"

afterEach(() => document.body.replaceChildren())

function Pick() {
  const [picked, setPicked] = useState("b")
  return (
    <Segments aria-label="Size">
      {["a", "b", "c"].map((one) => (
        <Segment
          key={one}
          checked={one === picked}
          onClick={() => setPicked(one)}
        >
          {one}
        </Segment>
      ))}
    </Segments>
  )
}

test("Tab stops at the one picked, and the arrows pick the next, round the ends", async () => {
  const host = document.body.appendChild(document.createElement("div"))
  await act(async () => createRoot(host).render(<Pick />))
  const radios = [...host.querySelectorAll<HTMLElement>("[role=radio]")]
  const stops = () => radios.map((one) => one.tabIndex)
  const picked = () =>
    radios.find((one) => one.getAttribute("aria-checked") === "true")
  expect(stops()).toEqual([-1, 0, -1])
  radios[1]!.focus()
  const press = (key: string) =>
    act(async () => {
      document.activeElement!.dispatchEvent(
        new KeyboardEvent("keydown", { key, bubbles: true })
      )
    })
  await press("ArrowRight")
  expect(picked()?.textContent).toBe("c")
  expect(document.activeElement).toBe(radios[2])
  await press("ArrowRight")
  expect(picked()?.textContent).toBe("a")
  await press("ArrowLeft")
  expect(picked()?.textContent).toBe("c")
  expect(stops()).toEqual([-1, -1, 0])
})
