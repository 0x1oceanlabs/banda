/**
 * The setup of a machine's browser for Agents in words (ADR 0132; the
 * sheet is ADR 0140's): what its row in Settings says and the one button
 * it has, and what its sheet's head and foot say. Its steps and their
 * lines are the engine's. Pure, so plain tests cover it; the row and the
 * sheet only draw it.
 */
import type { Setup } from "@banda/contract/browser"
import { stoppedAt, type Tone } from "@banda/ui/lib/setup"

export type RowWords = {
  line: string
  tone?: Tone
  /** What its one button says; none when there is nothing to do. */
  button?: string
}

const asks = (setup: Setup) => setup.steps.some((step) => step.state === "asks")

/** What the row says of the setup. */
export function rowOf(setup: Setup): RowWords {
  if (setup.steps.length === 0) return { line: "Not on this system yet" }
  if (setup.running) {
    if (asks(setup))
      return { line: "Waits for your password", tone: "asks", button: "Show" }
    const running = setup.steps.find((step) => step.state === "running")
    return {
      line: running?.word ? `Setting up · ${running.word}` : "Setting up",
      button: "Show",
    }
  }
  if (setup.ready) return { line: `${setup.name} · ready` }
  const stopped = stoppedAt(setup)
  if (stopped)
    return {
      // A row has room for why, not for what follows from it.
      line: `Stopped · ${(stopped.note ?? stopped.name).split(": ")[0]!.replace(/\.$/, "")}`,
      tone: "failed",
      button: "Try again",
    }
  return { line: "Not set up on this computer", button: "Set up" }
}

/** What the sheet's head says: its title, and a line under it. */
export function headOf(setup: Setup): { title: string; says: string } {
  if (setup.running)
    return {
      title: "Setting up the browser",
      says: asks(setup)
        ? "Ubuntu asks for your password in a window of its own."
        : "You can close this. It goes on, and its row says where it is.",
    }
  if (setup.ready)
    return {
      title: "The browser for Agents is ready",
      says: "Agents open pages in it when no window is open.",
    }
  const left = setup.steps.filter((step) => step.state !== "done").length
  const stopped = stoppedAt(setup)
  // What is, not what broke: nothing is lost (#3369).
  if (stopped)
    return {
      title: left === 1 ? "One step left" : `${left} steps left`,
      says: stopped.note ?? `${stopped.name} did not finish. Nothing is lost.`,
    }
  return {
    title: "Set up the browser for Agents",
    says: `${left === 1 ? "One step" : `${left} steps`}, under a minute. Agents open pages in it when no window is open.`,
  }
}

/** The quiet line beside the sheet's button: what the system will ask. */
export function footOf(setup: Setup): string | undefined {
  if (setup.ready || stoppedAt(setup)) return undefined
  if (setup.running)
    return asks(setup) ? "Banda never sees your password." : undefined
  const allows = setup.steps.some(
    (step) => step.id === "allow" && step.state !== "done"
  )
  return allows ? "Ubuntu asks for your password once." : undefined
}
