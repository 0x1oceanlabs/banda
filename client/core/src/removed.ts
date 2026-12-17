import type { ProjectId, ProjectSummary } from "@banda/contract"
import { type Readable, Store } from "./store"

/**
 * Whether a Project was removed while this window is open: its machine's
 * engine said it, then no more, and none says it now. It is told again as
 * one goes. A list a window drew from before, or a Project only put ahead
 * of one, says nothing here (#3970).
 */
export class RemovedProjects implements Readable<
  (project: ProjectId) => boolean
> {
  /** What each machine's engine said last, by the machine's ID. */
  readonly #last = new Map<ProjectId, readonly ProjectId[]>()
  /** Those that ever went from such a list. */
  readonly #gone = new Store<ReadonlySet<ProjectId>>(new Set())

  /** Takes the Projects the engine of `machine` says it has now. One that
   * went while the window did not hear that machine is found as it says
   * its list again. */
  said(machine: ProjectId, projects: readonly ProjectSummary[]): void {
    const ids = projects.map((one) => one.id)
    const went = this.#last.get(machine)?.filter((id) => !ids.includes(id))
    this.#last.set(machine, ids)
    if (went?.length) this.#gone.set(new Set([...this.#gone.get(), ...went]))
  }

  readonly get = () => (project: ProjectId) =>
    this.#gone.get().has(project) &&
    ![...this.#last.values()].some((ids) => ids.includes(project))

  readonly subscribe = this.#gone.subscribe
}
