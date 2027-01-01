/**
 * What a draft shows before its Task starts: each Harness's settings and
 * models, and what a message can ask it to run. In No Project, those are
 * the Harness's own commands and skills, no Project's (#2289).
 */
import { useMemo } from "react"
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { Defaults, Offer, OwnCommands } from "@banda/contract/agents"
import type { HarnessView } from "@banda/contract/harnesses"
import { READ_AGAIN, type Source, useLive } from "@banda/ui/hooks/use-live"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { openProjects } from "@banda/ui/lib/projects"

/** Where a new Thread's defaults are read: its own `project`; in No
 * Project, which has none, the first open Project of its machine; `null`
 * where there is no such Project, and none while its list is not read. */
export function useDefaultsProject(
  engine: Engine,
  project: ProjectId | undefined
): ProjectId | null | undefined {
  const { listed } = useProjects(engine)
  if (project) return project
  if (listed.state === "loading") return undefined
  if (listed.state !== "ready") return null
  const first = openProjects(listed.value).find((one) => !one.archived)
  return first?.id ?? null
}

const NONE: Record<string, Defaults> = {}

/** The facts that say a Harness offers something new. */
const OFFERED = {
  module: "agents",
  kinds: ["thread.offered", "harness.offered"],
}

/**
 * What a new Thread on each of `harnesses` starts with: the mode the
 * fence allows, or agents.toml's, what the Harness last offered, such as
 * its models, and the accounts its machine starts one on. Read again as
 * that machine's agents.toml is `told` to read otherwise. One its engine
 * refuses is left out, and hides none of the others: with each refused it
 * is empty.
 */
export function useHarnessDefaults(
  engine: Engine,
  project: ProjectId,
  offered: HarnessView[] | null,
  told: number
): Record<string, Defaults> | undefined {
  type Every = { at: number; each: Record<string, Defaults> }
  // By their ids: the list read again as it was is the same source, and
  // what it read stays drawn.
  const ids = offered?.map((h) => h.id).join("\n") ?? ""
  const source = useMemo<Source<Every> | null>(() => {
    const harnesses = ids.split("\n")
    return ids === ""
      ? null
      : {
          read: async () => {
            let refused: unknown
            const read = await Promise.all(
              harnesses.map((harness) =>
                engine.call("agents.defaults", { harness }, { project }).then(
                  (defaults) => [[harness, defaults] as const],
                  (error: unknown) => {
                    if (!(error instanceof Refused)) throw error
                    refused = error
                    return []
                  }
                )
              )
            )
            const each = read.flat()
            if (each.length === 0) throw refused
            return {
              // The earliest, so nothing offered since any read is missed.
              at: Math.min(...each.map(([, { at }]) => at)),
              each: Object.fromEntries(each),
            }
          },
          filter: OFFERED,
          apply: () => READ_AGAIN,
        }
  }, [engine, project, ids])
  const live = useLive(engine, project, source, told)
  if (live.state === "refused") return NONE
  return live.state === "ready" ? live.view.each : undefined
}

/** `offer` as a draft in No Project shows it: with the commands and skills
 * of `own` alone, and none until its Harness says them. The ones of the
 * Project it was read in are never shown. */
export const inNoProject = (
  offer: Offer,
  own: Pick<OwnCommands, "slash_commands" | "skills"> | undefined
): Offer => ({
  ...offer,
  slash_commands: own?.slash_commands ?? [],
  skills: own?.skills ?? [],
})

/**
 * What a draft on `harness` offers: `offer`, as read in `project`; and in
 * No Project, where `harness` is given, with the Harness's own commands,
 * read again as it says them or its account changes.
 */
export function useOwnOffer(
  engine: Engine,
  project: ProjectId | undefined,
  harness: string | null,
  offer: Offer | undefined
): Offer | undefined {
  // One that is off has no `offer`, and is refused: read once it is on.
  const on = offer !== undefined
  const source = useMemo<Source<OwnCommands> | null>(
    () =>
      harness && project && on
        ? {
            read: () =>
              engine.call("agents.commands", { harness }, { project }),
            filter: { module: "agents", kinds: ["harness.offered"] },
            apply: () => READ_AGAIN,
          }
        : null,
    [engine, project, harness, on]
  )
  const live = useLive(engine, project ?? "", source)
  const own = live.state === "ready" ? live.view : undefined
  return useMemo(
    () => (offer && harness !== null ? inNoProject(offer, own) : offer),
    [offer, harness, own]
  )
}
