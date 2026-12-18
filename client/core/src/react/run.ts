import { createContext, useContext } from "react"
import type { Run } from "../run"

/**
 * The Window's run (ADR 0087, decision 11): it acts with the Window's Here
 * as it runs, the Pane in focus, as each action reads where the Person is
 * then; what a part means it on says so in `args`. The Window gives it,
 * and a Pane's own window one that hands each action to the Window
 * (#4122); outside them nothing runs, as in a test.
 */
export const RunContext = createContext<Run>(() => undefined)

/**
 * Runs an action by its id, the Window's, the Tiling's or an App's, with
 * the Window's Here as it runs: how the sidebar list, the Thread menus,
 * the machine label and the Bar's widgets do what the Person asks. No
 * widget on the Bar has a Tile of its own, so each acts where the Person
 * is, as a key does; none needs a Here of another Tile's, and none was
 * built.
 */
export function useRun(): Run {
  return useContext(RunContext)
}
