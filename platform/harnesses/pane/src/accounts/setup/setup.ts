/**
 * A Harness's setup in words (ADR 0140, decisions 6 and 9): what its row
 * says and the one button it has, and what its sheet's head says. All of
 * it from the steps the engine gave: this names no Harness. Pure, so plain
 * tests cover it; the row and the sheet only draw it.
 */
import type { Setup, SetupStep } from "@banda/contract/harnesses"
import { stepsLeft, stoppedAt, type Tone } from "@banda/ui/lib/setup"
import { deviceInstructions } from "../login-output"

export type RowWords = {
  line: string
  tone?: Tone
  /** What its one button says; none when there is nothing to do. */
  button?: string
}

const at = (setup: Setup, state: SetupStep["state"]) =>
  setup.steps.findIndex((step) => step.state === state)

/** The id of the history's step, Git's: a Harness runs without it. */
export const HISTORY = "git"

/** Whether its CLI is there, so signing in is what is left. */
export const installed = (setup: Setup) =>
  setup.steps.some((step) => step.id === "install" && step.state === "done")

/** What a Harness's row says of its setup. */
export function rowOf(setup: Setup, machine?: string): RowWords {
  const { steps } = setup
  if (steps.length === 0) return { line: "Set up by you" }
  if (setup.running) {
    const asks = steps[at(setup, "asks")]
    if (asks)
      return {
        line: `Waits for you · ${asks.name}`,
        tone: "asks",
        button: "Show",
      }
    const running = Math.max(at(setup, "running"), 0)
    return {
      line: `Setting up · ${running + 1} of ${steps.length}`,
      button: "Show",
    }
  }
  if (setup.ready) return { line: "Ready", tone: "ready" }
  if (setup.sign_in_unknown)
    return { line: "Couldn’t check sign-in", button: "Check again" }
  const stopped = stoppedAt(setup, HISTORY)
  if (stopped)
    return {
      // What is left, calm; its button names the act, its sheet why (#3378).
      line: stepsLeft(setup, HISTORY),
      // The next act, as the sheet's button says it too.
      button: AGAIN[stopped.id] ?? "Try again",
    }
  return installed(setup)
    ? { line: "Not signed in", button: "Sign in" }
    : {
        line: machine ? "Not installed on " + machine : "Not on this computer",
        button: "Set up",
      }
}

/** What a sheet's head says: its title, and a line under it. */
export function headOf(setup: Setup): { title: string; says: string } {
  const { name } = setup
  if (setup.running) {
    if (setup.login)
      return {
        title: `Sign in to ${name}`,
        says: setup.device_login
          ? deviceInstructions
          : "Its sign-in page opens in your browser. Sign in there, then come back.",
      }
    if (at(setup, "asks") >= 0)
      return {
        title: `Setting up ${name}`,
        says: "Your system asks you to allow the installer.",
      }
    return {
      title: `Setting up ${name}`,
      says: "You can close this. It goes on, and its row says where it is.",
    }
  }
  if (setup.ready)
    return { title: `${name} is ready`, says: "You can write to it now." }
  const stopped = stoppedAt(setup, HISTORY)
  if (setup.sign_in_unknown)
    return {
      title: "Couldn’t check sign-in",
      says: `${name} · Installed. If you’ve signed in, check again.`,
    }
  // What is, not what broke: the Person has lost nothing (#3369).
  if (stopped)
    return {
      title: stepsLeft(setup, HISTORY),
      says: `${stopped.name} did not finish. Nothing is lost.`,
    }
  const left = setup.steps.filter((step) => step.state !== "done")
  const steps = left.length === 1 ? "One step" : `${left.length} steps`
  if (!setup.steps.some((step) => step.id === "sign_in"))
    return { title: `Set up ${name}`, says: `${steps}, a few minutes.` }
  // Git's install asks the system, in its own window (#3359).
  const asks = left.some((step) => step.id === HISTORY)
    ? "Banda runs them: you answer your system once, and sign in."
    : "Banda runs them, and asks you only to sign in."
  return { title: `Set up ${name}`, says: `${steps}, a few minutes. ${asks}` }
}

const AGAIN: Readonly<Record<string, string>> = {
  install: "Install again",
  sign_in: "Sign in again",
}
