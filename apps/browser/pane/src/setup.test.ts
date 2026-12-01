import { expect, test } from "vitest"
import type { Setup, SetupStep } from "@banda/contract/browser"
import { footOf, headOf, rowOf } from "./setup"

const step = (
  id: "allow" | "download",
  state: SetupStep["state"],
  more: Partial<SetupStep> = {}
): SetupStep => ({
  id,
  name: id === "allow" ? "Allow" : "Download",
  says: "",
  state,
  ...more,
})

const setup = (steps: SetupStep[], more: Partial<Setup> = {}): Setup => ({
  name: "Chromium 156",
  steps,
  running: false,
  ready: steps.length > 0 && steps.every((one) => one.state === "done"),
  output: "",
  ...more,
})

const NO_DIALOG =
  "Ubuntu showed no password window: this computer has no screen session."

test("the row says where the setup is, and has one button or none", () => {
  const fresh = setup([step("allow", "waiting"), step("download", "waiting")])
  expect(rowOf(fresh)).toEqual({
    line: "Not set up on this computer",
    button: "Set up",
  })
  const asking = setup([step("allow", "asks"), step("download", "waiting")], {
    running: true,
  })
  expect(rowOf(asking)).toEqual({
    line: "Waits for your password",
    tone: "asks",
    button: "Show",
  })
  const fetching = setup(
    [
      step("allow", "done", { word: "Allowed" }),
      step("download", "running", { word: "62 of 126 MB", share: 49 }),
    ],
    { running: true }
  )
  expect(rowOf(fetching)).toEqual({
    line: "Setting up · 62 of 126 MB",
    button: "Show",
  })
  expect(rowOf(setup([step("download", "done")]))).toEqual({
    line: "Chromium 156 · ready",
  })
  const stopped = setup([
    step("allow", "failed", { note: NO_DIALOG }),
    step("download", "waiting"),
  ])
  expect(rowOf(stopped)).toEqual({
    line: "Stopped · Ubuntu showed no password window",
    tone: "failed",
    button: "Try again",
  })
  expect(rowOf(setup([]))).toEqual({ line: "Not on this system yet" })
})

test("the sheet's head follows the setup, and says why it stopped", () => {
  const fresh = setup([step("allow", "waiting"), step("download", "waiting")])
  expect(headOf(fresh)).toEqual({
    title: "Set up the browser for Agents",
    says: "2 steps, under a minute. Agents open pages in it when no window is open.",
  })
  expect(headOf(setup([step("download", "waiting")])).says).toMatch(
    /^One step,/
  )
  const asking = setup([step("allow", "asks"), step("download", "waiting")], {
    running: true,
  })
  expect(headOf(asking)).toEqual({
    title: "Setting up the browser",
    says: "Ubuntu asks for your password in a window of its own.",
  })
  const fetching = setup([step("download", "running")], { running: true })
  expect(headOf(fetching).says).toMatch(/^You can close this\./)
  const stopped = setup([
    step("allow", "failed", { note: NO_DIALOG }),
    step("download", "waiting"),
  ])
  expect(headOf(stopped)).toEqual({
    title: "Setting up stopped",
    says: NO_DIALOG,
  })
  expect(headOf(setup([step("download", "done")])).title).toBe(
    "The browser for Agents is ready"
  )
})

test("the sheet's foot says what the system asks, only where it does", () => {
  const fresh = setup([step("allow", "waiting"), step("download", "waiting")])
  expect(footOf(fresh)).toBe("Ubuntu asks for your password once.")
  const asking = setup([step("allow", "asks"), step("download", "waiting")], {
    running: true,
  })
  expect(footOf(asking)).toBe("Banda never sees your password.")
  expect(footOf(setup([step("download", "waiting")]))).toBeUndefined()
  const stopped = setup([
    step("allow", "failed", { note: NO_DIALOG }),
    step("download", "waiting"),
  ])
  expect(footOf(stopped)).toBeUndefined()
  expect(
    footOf(setup([step("download", "running")], { running: true }))
  ).toBeUndefined()
})
