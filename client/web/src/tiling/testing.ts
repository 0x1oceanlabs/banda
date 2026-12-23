/**
 * The Window's hosts as the router reads them (`Hosts`), for the tests of
 * what goes through it: this machine with its Project "mine" and its Host
 * scope m0, and arc, live, with "r1" and its Host scope m1. For tests
 * alone: the router's own tests, over the real `KeptHosts`, are the core's
 * (`client/core/src/route.test.ts`).
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Hosts, KeptHosts, Machine, Shown } from "@banda/core"

/** arc's Project, and this machine's. */
export const R1 = "r1" as ProjectId
export const MINE = "mine" as ProjectId

/** A Pane of arc's "r1", where its args name arc, as its Frame hands it
 * in memory. */
export const ON_ARC = { project: R1, pane: { args: { host: "arc" } } }

/**
 * The hosts with arc's engine open, its welcome listing `modules`; none
 * before it said. This machine wins an ID both have; a Project no machine
 * has is the host an old arrangement's args name, else no machine's, and
 * an act on it fails closed (`KeptHosts.hostOf`).
 */
export function arcHosts(
  modules: readonly string[] | undefined
): Hosts & Pick<KeptHosts, "reread"> {
  const arc = {
    name: "arc",
    named: { name: "arc", icon: "server" },
    state: { name: "arc", ssh: "arc", state: "live" },
    projects: [{ id: R1 } as ProjectSummary],
  } as unknown as Shown
  const machines: Machine[] = [
    { machine: "m0" as ProjectId, state: "live", projects: [] },
    { host: "arc", machine: "m1" as ProjectId, state: "live", projects: [] },
  ]
  return {
    get: () => [arc],
    hostOf: (project, named) => {
      const scope = machines.find((one) => one.machine === project)
      if (scope) return scope.host
      if (project === MINE) return undefined
      return project === R1 ? "arc" : (named ?? null)
    },
    seen: (name) => ({ name, icon: "server" }),
    machines: { get: () => machines, subscribe: () => () => undefined },
    modulesOf: (name) => (name === "arc" ? modules : undefined),
    sessionOf: () => {
      throw new Error("These hosts have no sessions.")
    },
    reread: () => Promise.resolve(),
  }
}

/**
 * A UUID for the short `name` (15 letters at most), the same each time:
 * the Tiling's model reads every ID as one, as the engine makes them.
 */
export function uid(name: string): string {
  const hex = Array.from(name, (one) => one.charCodeAt(0).toString(16))
    .join("")
    .padStart(30, "0")
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-4${hex.slice(12, 15)}-8${hex.slice(15, 18)}-${hex.slice(18)}`
}
