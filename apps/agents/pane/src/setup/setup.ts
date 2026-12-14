/**
 * A Harness's setup in words (ADR 0140, decisions 6 and 9): what its row
 * says and the one button it has, and what its sheet's head says. All of
 * it from the steps the engine gave: this names no Harness. Pure, so plain
 * tests cover it; the row and the sheet only draw it.
 */
import type { Setup, SetupStep } from "@banda/contract/harnesses"
import { stoppedAt, type Tone } from "@banda/ui/lib/setup"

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

/** What a Harness's row says of its setup. */
export function rowOf(setup: Setup): RowWords {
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
  const stopped = stoppedAt(setup, HISTORY)
  if (stopped)
    return {
      // Its first sentence: the sheet says the rest.
      line: `Stopped · ${stopped.note?.split(/(?<=[.!?]) /)[0] ?? stopped.name}`,
      tone: "failed",
      button: "Try again",
    }
  const installed = steps.some(
    (step) => step.id === "install" && step.state === "done"
  )
  return installed
    ? { line: "Not signed in", button: "Sign in" }
    : { line: "Not on this computer", button: "Set up" }
}

/** What a sheet's head says: its title, and a line under it. */
export function headOf(setup: Setup): { title: string; says: string } {
  const { name } = setup
  if (setup.running) {
    if (setup.login)
      return {
        title: `Sign in to ${name}`,
        says: "Its sign-in page opens in your browser. Sign in there, then come back.",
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
  const left = setup.steps.filter((step) => step.state !== "done")
  const stopped = stoppedAt(setup, HISTORY)
  // What is, not what broke: the Person has lost nothing (#3369).
  if (stopped) {
    const more = left.filter((step) => step.id !== HISTORY).length
    return {
      title: more === 1 ? "One step left" : `${more} steps left`,
      says: `${stopped.name} did not finish. Nothing is lost.`,
    }
  }
  const steps = left.length === 1 ? "One step" : `${left.length} steps`
  // Git's install asks the system, in its own window (#3359).
  const asks = left.some((step) => step.id === HISTORY)
    ? "Banda runs them: you answer your system once, and sign in."
    : "Banda runs them, and asks you only to sign in."
  return { title: `Set up ${name}`, says: `${steps}, a few minutes. ${asks}` }
}

/** What the sheet's button says: the next act, once a step stopped it. */
export function startOf(setup: Setup): string {
  const stopped = stoppedAt(setup, HISTORY)
  if (stopped) return AGAIN[stopped.id] ?? "Try again"
  return rowOf(setup).button ?? "Set up"
}

const AGAIN: Readonly<Record<string, string>> = {
  install: "Install again",
  sign_in: "Sign in again",
}
