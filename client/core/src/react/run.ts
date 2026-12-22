import { createContext, useContext } from "react"
import type { Args } from "../run"
import type { Route } from "../route"

/** A local caller can ask whether the action's host confirmed a write,
 * as Undo of Close does. A refusal or no write answers false. The
 * callback stays in this window, outside the JSON args (#5081). */
export type RunHere = (
  action: string,
  args?: Args,
  onResult?: (accepted: boolean) => void
) => void

/**
 * The Window's run (ADR 0087, decision 11): it acts with the Window's Here
 * as it runs, the Pane in focus, as each action reads where the Person is
 * then; what a part means it on says so in `args`. The Window gives it,
 * and a Pane's own window one that hands each action to the Window
 * (#4122); outside them nothing runs, as in a test.
 */
export const RunContext = createContext<RunHere>(() => undefined)

/**
 * Runs an action by its id, the Window's, the Tiling's or an App's, with
 * the Window's Here as it runs: how the sidebar list, the Thread menus,
 * the machine label and the Bar's widgets do what the Person asks. No
 * widget on the Bar has a Tile of its own, so each acts where the Person
 * is, as a key does; none needs a Here of another Tile's, and none was
 * built.
 */
export function useRun(): RunHere {
  return useContext(RunContext)
}

/** Whether an action runs where the Person is, as the router says, by its
 * id and args, without running it (ADR 0106, law 6): what a menu outside
 * a Pane offers, as a Pane asks its own `runs` (#4447). */
export type Runs = (action: string, args?: Args) => Pick<Route, "runs">

/** The Window's `Runs`; outside it everything runs, as in a test. */
export const RunsContext = createContext<Runs>(() => ({ runs: true }))

/** The Window's `Runs`, by which a menu offers only what runs. */
export function useRuns(): Runs {
  return useContext(RunsContext)
}
