import { expect, test } from "vitest"
import type { Setup, SetupStep } from "@banda/contract/harnesses"
import { stepWord, stoppedAt } from "@banda/ui/lib/setup"
import { headOf, rowOf } from "./setup"

const step = (
  id: string,
  state: SetupStep["state"],
  note?: string
): SetupStep => ({
  id,
  name: id === "install" ? "Codex" : id === "git" ? "Git" : "Sign in",
  says: "",
  state,
  ...(note && { note }),
})

const setup = (
  states: [SetupStep["state"], SetupStep["state"], SetupStep["state"]],
  more: Partial<Setup> = {}
): Setup => ({
  harness: "codex",
  name: "Codex",
  steps: [
    step("git", states[0]),
    step("install", states[1]),
    step("sign_in", states[2]),
  ],
  running: false,
  ready: states[1] === "done" && states[2] === "done",
  output: "",
  ...more,
})

test("installation alone does not promise a provider sign-in", () => {
  const plan = setup(["done", "waiting", "waiting"])
  plan.steps.pop()
  expect(headOf(plan).says).toBe("One step, a few minutes.")
})

test("a row says where its Harness is, and has one button or none", () => {
  expect(rowOf(setup(["waiting", "waiting", "waiting"]))).toEqual({
    line: "Not on this computer",
    button: "Set up",
  })
  expect(rowOf(setup(["done", "done", "waiting"]))).toEqual({
    line: "Not signed in",
    button: "Sign in",
  })
  expect(
    rowOf(setup(["done", "running", "waiting"], { running: true }))
  ).toEqual({ line: "Setting up · 2 of 3", button: "Show" })
  expect(
    rowOf(setup(["done", "done", "asks"], { running: true, login: "l" }))
  ).toEqual({ line: "Waits for you · Sign in", tone: "asks", button: "Show" })
  expect(rowOf(setup(["done", "done", "done"]))).toEqual({
    line: "Ready",
    tone: "ready",
  })
})

test("a Git that failed stops no Harness that is ready", () => {
  const ready = setup(["failed", "done", "done"])
  expect(stoppedAt(ready)).toBeUndefined()
  expect(rowOf(ready).line).toBe("Ready")
  expect(headOf(ready).title).toBe("Codex is ready")
  // Nor one stopped before it was: the history's step stopped nothing.
  const stopped = setup(["failed", "waiting", "waiting"])
  stopped.steps[0] = step("git", "failed", "Off for now. No Git.")
  expect(rowOf(stopped)).toEqual({
    line: "Not on this computer",
    button: "Set up",
  })
  expect(headOf(stopped).title).toBe("Set up Codex")
})

test("a setup that stopped says what is left, calm, and its next act", () => {
  const stopped = setup(["done", "waiting", "waiting"])
  stopped.steps[1] = step("install", "failed", "no connection")
  // No colour of alarm: the sheet says why (#3378).
  expect(rowOf(stopped)).toEqual({
    line: "2 steps left",
    button: "Install again",
  })
  // The head says what is, and the button the next act (#3369).
  expect(headOf(stopped)).toEqual({
    title: "2 steps left",
    says: "Codex did not finish. Nothing is lost.",
  })
  const signIn = setup(["failed", "done", "failed"])
  expect(headOf(signIn).title).toBe("One step left")
  expect(rowOf(signIn)).toEqual({
    line: "One step left",
    button: "Sign in again",
  })
})

test("a Harness with no steps is its Person's to set up", () => {
  const own = { ...setup(["done", "done", "done"]), steps: [] }
  expect(rowOf(own)).toEqual({ line: "Set up by you" })
})

test("a sheet's head follows the setup", () => {
  expect(headOf(setup(["done", "waiting", "waiting"])).title).toBe(
    "Set up Codex"
  )
  expect(headOf(setup(["done", "done", "waiting"])).says).toMatch(/^One step,/)
  expect(
    headOf(setup(["done", "running", "waiting"], { running: true })).title
  ).toBe("Setting up Codex")
  expect(
    headOf(setup(["done", "done", "asks"], { running: true, login: "l" })).title
  ).toBe("Sign in to Codex")
})

test("a sheet's head says the system asks once, while Git's step is left (#3359)", () => {
  expect(headOf(setup(["waiting", "waiting", "waiting"])).says).toBe(
    "3 steps, a few minutes. Banda runs them: you answer your system once, and sign in."
  )
  expect(headOf(setup(["done", "waiting", "waiting"])).says).toBe(
    "2 steps, a few minutes. Banda runs them, and asks you only to sign in."
  )
})

test("a step that waits says nothing at its right", () => {
  expect(stepWord(step("install", "waiting"))).toBeUndefined()
  expect(stepWord(step("install", "asks"))).toBe("Waits for you")
})

test("an unconfirmed sign-in offers a check, never a new login or installation", () => {
  const unknown = setup(["done", "done", "waiting"], { sign_in_unknown: true })
  expect(rowOf(unknown)).toEqual({
    line: "Couldn’t check sign-in",
    button: "Check again",
  })
  expect(headOf(unknown).title).toBe("Couldn’t check sign-in")
  expect(rowOf({ ...unknown, running: true }).button).toBe("Show")
  expect(rowOf({ ...unknown, sign_in_unknown: false }).button).toBe("Sign in")
})

test("only a device login asks the Person to enter the code on the page", () => {
  const active = setup(["done", "done", "asks"], {
    running: true,
    login: "login",
  })
  expect(headOf({ ...active, device_login: true }).says).toContain(
    "enter the code on the sign-in page"
  )
  expect(headOf(active).says).toContain("opens in your browser")
})
