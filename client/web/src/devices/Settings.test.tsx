// @vitest-environment happy-dom
/**
 * Settings → Devices to one who may not read them (#4060): the engine
 * lets an admin alone, which the section says in a quiet line.
 */
import { Refused } from "@banda/contract"
import type { SectionProps } from "@banda/ui/settings"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"

// A browser that takes pushes, as a member's phone does.
vi.mock("./push", () => ({ useStand: () => "on" }))

const { DevicesSettings } = await import("./Settings")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
})

/** The section of a machine that refuses its devices with `refusal`. */
async function shown(refusal: Refused) {
  const call = async () => {
    throw refusal
  }
  const props = {
    engine: { call, stream: () => () => {} },
  } as unknown as SectionProps
  const root = document.createElement("div")
  document.body.append(root)
  roots.push(createRoot(root))
  await act(async () => roots.at(-1)!.render(<DevicesSettings {...props} />))
  await act(async () => {})
  return root
}

test("one who is no admin reads that an admin sees the devices, and no refusal", async () => {
  const root = await shown(
    new Refused({
      code: "forbidden",
      message: "Only an admin of this machine changes this.",
    })
  )
  expect(root.textContent).toMatch(/An admin of .+ sees the devices/)
  expect(root.textContent).not.toContain("Invite a device")
  expect(root.querySelector(".text-destructive")).toBeNull()
  // Their own device's pushes stay theirs to turn.
  expect(root.querySelector('[data-key="push"]')).not.toBeNull()
})

test("another refusal is said as the engine words it", async () => {
  const root = await shown(
    new Refused({ code: "invalid", message: "devices.toml does not read." })
  )
  expect(root.querySelector(".text-destructive")?.textContent).toBe(
    "devices.toml does not read."
  )
  expect(root.querySelector('[data-key="push"]')).not.toBeNull()
})
