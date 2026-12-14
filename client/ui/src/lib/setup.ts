/**
 * A setup the engine runs in steps (ADR 0140, decision 2), as its sheet
 * draws it: a Harness's, or the browser's for Agents. The engine gives
 * the steps in its own words; these are the few words every setup shares.
 * Pure, so plain tests cover it.
 */

/** One step, as the engine says it. */
export type StepOf = {
  id: string
  name: string
  /** What it is for, in one line. */
  says: string
  state: "waiting" | "running" | "asks" | "done" | "failed"
  /** What it says of where it is: why it stopped, or what the Person
   * does for it. */
  note?: string
  /** What it says of itself in place of its state's word. */
  word?: string
  /** How far it is while it runs, out of 100. */
  share?: number
}

/** A setup, as the engine says it. */
export type SetupOf = {
  steps: StepOf[]
  running: boolean
  ready: boolean
  /** What its programs printed, or what a step that stopped leaves the
   * Person to do. */
  output: string
}

/** Who a row's colour calls: the Person, or no one, as it is ready. A
 * setup is never drawn as broken (#3378). */
export type Tone = "asks" | "ready"

/** The class of each tone. */
export const TONE: Readonly<Record<Tone, string>> = {
  asks: "text-attention",
  ready: "text-added",
}

/** The step that stopped a setup: the last one failed, as a later step
 * holds back more, but never `alone`, the step that holds back nothing.
 * None while it runs, or once it is ready. */
export function stoppedAt<S extends StepOf>(
  setup: Pick<SetupOf, "running" | "ready"> & { steps: S[] },
  alone?: string
): S | undefined {
  if (setup.running || setup.ready) return undefined
  return setup.steps.findLast(
    (step) => step.state === "failed" && step.id !== alone
  )
}

/** How many steps a stopped setup has left, as its head says it: "One
 * step left". `alone`, the step that holds back nothing, is not one. */
export function stepsLeft(
  setup: Pick<SetupOf, "steps">,
  alone?: string
): string {
  const left = setup.steps.filter(
    (step) => step.state !== "done" && step.id !== alone
  ).length
  return left === 1 ? "One step left" : `${left} steps left`
}

/** What a stopped setup's row says: what is left, and the step it
 * stopped at, calm; its sheet says why (#3378). */
export function leftAt(
  setup: Pick<SetupOf, "steps">,
  stopped: Pick<StepOf, "name">,
  alone?: string
): string {
  return `${stepsLeft(setup, alone)} · ${stopped.name}`
}

/** What a step says of itself at its right; nothing while it waits. */
export function stepWord(step: StepOf): string | undefined {
  if (step.word) return step.word
  switch (step.state) {
    case "done":
      return "Done"
    case "running":
      return "Working"
    case "asks":
      return "Waits for you"
    case "failed":
      return "Not yet"
    default:
      return undefined
  }
}
