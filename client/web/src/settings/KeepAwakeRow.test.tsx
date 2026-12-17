// @vitest-environment happy-dom
import type { Setting } from "@banda/contract/settings"
import { act, type ComponentProps } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { KeepAwakeRow } from "./KeepAwakeRow"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root
let body: HTMLElement
beforeEach(() => {
  vi.useFakeTimers()
  body = document.body.appendChild(document.createElement("div"))
  root = createRoot(body)
})
afterEach(async () => {
  await act(async () => root.unmount())
  vi.useRealTimers()
  document.body.replaceChildren()
})

const draw = (props: Partial<ComponentProps<typeof KeepAwakeRow>>) =>
  act(async () =>
    root.render(
      <KeepAwakeRow
        name="arc"
        setting={undefined}
        busy={false}
        onPick={async () => true}
        {...props}
      />
    )
  )
const trigger = () => body.querySelector<HTMLElement>("[role=combobox]")!
const go = (minutes: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(minutes * 60_000)
  })

test("as the clock passes 18:00 the row writes nothing by itself, and shows off once its time is past", async () => {
  vi.setSystemTime(new Date(2026, 11, 17, 17, 30, 30))
  const onPick = vi.fn(async () => true)
  await draw({ onPick })
  expect(trigger().textContent).toMatch(/^Off/)
  // Focused once, the list's items stay.
  await act(async () => trigger().focus())
  await go(1)
  const value = new Date(2026, 11, 17, 18, 30).toISOString()
  const setting: Setting = { value, from: { layer: "file" } }
  await draw({ onPick, setting })
  expect(trigger().textContent).toMatch(/^Until 18:30/)
  await go(45)
  expect(trigger().textContent).toMatch(/^Until 18:30/)
  await go(20)
  expect(trigger().textContent).toMatch(/^Off/)
  expect(onPick).not.toHaveBeenCalled()
})

test("where nothing holds the machine, on Windows yet, it says so and takes no pick", async () => {
  await draw({ system: "Windows 11 Pro" })
  expect(body.textContent).toContain("Not on Windows yet.")
  expect(trigger()).toHaveProperty("disabled", true)
})
