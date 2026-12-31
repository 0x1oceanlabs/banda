/**
 * Where a new Task or Arc may start (ADR 0231, decisions 3 and 4): the
 * Projects its box offers, those of the machine it is on and then the
 * ones only another has, and the machines, each with the Project it would
 * go to there or why it cannot. Pure, so plain tests cover it;
 * `NewThread.tsx` draws it.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Machine } from "@banda/core/react"
import { arcClock } from "../thread/arc-words"

/** This machine before its engine says its name. */
export const THIS_MACHINE: NonNullable<Machine["named"]> = {
  name: "This machine",
  icon: "desktop",
}

/** A machine it may start on: its No Project, once its Host scope's ID is
 * known, and its Projects. */
export type Group = {
  /** The machine's key in `hosts.toml`; none for this machine. */
  host?: string
  /** Its name and icon; none for this machine's, or the Pane's own
   * outside a Window. */
  named?: Machine["named"]
  /** Whether it is out of reach, and since when, where that is known. */
  away: boolean
  since?: number
  /** Its Host scope's ID, which its No Project is. */
  machine?: ProjectId
  projects: readonly ProjectSummary[]
}

/**
 * The machines a new Task may start on (ADR 0095, decision 7): the
 * Window's `machines`, this one first, in the root's window and a
 * popped-out Pane's alike; outside a Window only `own`, the Pane's own
 * engine's, on the machine its Pane is on.
 */
export function groupsOf(
  machines: readonly Machine[] | undefined,
  own: Group
): Group[] {
  if (!machines) return [own]
  // The Pane's own engine may have named its No Project first, unless
  // the Window shows that ID on a machine already: a pick of it would
  // open there.
  const shown = new Set(
    machines.flatMap(({ machine, projects }) => [
      ...(machine === undefined ? [] : [machine]),
      ...projects.map((project) => project.id),
    ])
  )
  const first =
    own.machine === undefined || shown.has(own.machine)
      ? undefined
      : own.machine
  return machines.map(({ host, named, machine, state, away, projects }) => ({
    host,
    named,
    away: state === "away",
    ...(away !== undefined && { since: away }),
    machine: machine ?? (host === own.host ? first : undefined),
    projects,
  }))
}

/** A Project it may start in. */
export type ProjectOffer = {
  project: ProjectSummary
  /** The machine it goes to with it, where only another has it. */
  on?: Group
  /** Another here has its name, so its folder tells them apart. */
  twin: boolean
}

/** What tells an offer apart: its folder, and the machine it goes to. */
export const offerDetail = (
  { project, on, twin }: ProjectOffer,
  nameOf: (group: Group) => { name: string }
) =>
  [twin && project.folder, on && `on ${nameOf(on).name}`]
    .filter(Boolean)
    .join(" \u00b7 ")

/** What No Project says of where its Task works. */
export const OWN_FOLDER = "A folder of its own"

/** The account chosen on another machine, as this one has it, by its name
 * and its Harness: its ID may be another there. */
export const sameThere = <T extends { name: string; harness: string }>(
  offered: readonly T[],
  wanted: { name: string; harness: string }
) =>
  offered.find(
    (one) => one.name === wanted.name && one.harness === wanted.harness
  )

/** A machine it may start on, the one it is on too. */
export type MachineOffer = {
  group: Group
  /** The Project it goes to there; none where it cannot, and `why`. */
  to?: ProjectId
  why?: string
}

/** The Projects offered while it is on `host`: that machine's own, then
 * those only another that answers has, one for each source. */
export function projectsOffered(
  groups: readonly Group[],
  host: string | undefined
): ProjectOffer[] {
  const mine = groups.find((group) => group.host === host)?.projects ?? []
  const names = (projects: readonly ProjectSummary[], name: string) =>
    projects.filter((one) => one.name === name).length
  const had = new Set(mine.flatMap(({ source }) => source ?? []))
  const offers: ProjectOffer[] = mine.map((project) => ({
    project,
    twin: names(mine, project.name) > 1,
  }))
  for (const group of groups) {
    if (group.host === host || group.away) continue
    // Two folders of one source on one machine are both its own.
    const only = group.projects.filter(
      ({ source }) => source === undefined || !had.has(source)
    )
    for (const project of only) {
      if (project.source !== undefined) had.add(project.source)
      offers.push({
        project,
        on: group,
        twin: names(only, project.name) > 1,
      })
    }
  }
  return offers
}

/** The machines offered while it is on `host` in the Project `picked`, or
 * in none (`null`): the same Project is the one of the same source there.
 * One that has it not, or does not answer, is not to pick, and says why;
 * so is every other while its own machine does not list its Project, as
 * one archived: it never leaves it unsaid (ADR 0231, decision 4). */
export function machinesOffered(
  groups: readonly Group[],
  host: string | undefined,
  picked: ProjectSummary | undefined | null,
  now = Date.now()
): MachineOffer[] {
  return groups.map((group) => {
    if (group.host === host) return { group }
    if (group.away)
      return {
        group,
        why:
          group.since === undefined
            ? "away"
            : `away since ${arcClock(group.since, now)}`,
      }
    const to =
      picked === null
        ? group.machine
        : group.projects.find(
            ({ source }) => source !== undefined && source === picked?.source
          )?.id
    if (to !== undefined) return { group, to }
    return {
      group,
      why:
        picked === null
          ? "has not answered yet"
          : `no ${picked?.name ?? "such Project"} there`,
    }
  })
}
