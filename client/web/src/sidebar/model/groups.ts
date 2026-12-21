/** Partition active Tasks without changing their identity, machine or order. */
import type { ProjectSummary } from "@banda/contract"
import type { Entry, ProjectCall } from "./inbox"
import type { Row } from "./rows"

/** The Inbox's parts, in their order (decision 3). */
const PARTS = ["turn", "open", "working"] as const
type Part = (typeof PARTS)[number]
export type Parts = Partial<Record<Part, Entry[]>>

/** Where a group is: its Project and the other machine it is on. */
type Place = Pick<Row, "project" | "host">

export function groupsOf(
  parts: Parts,
  rootOf: (row: Row) => Row,
  asks: readonly ProjectCall[],
  origin: boolean
) {
  type Group = {
    first: Place
    parts: Parts
    asks: ProjectCall[]
    shared: boolean
  }
  const groups = new Map<string, Group>()
  const groupOf = (place: Place): Group => {
    const key =
      origin && !place.project.scratch && place.project.source
        ? "source:" + place.project.source
        : groupKey(place)
    const group = groups.get(key) ?? {
      first: place,
      parts: {},
      asks: [],
      shared: false,
    }
    if (
      place.host !== group.first.host ||
      place.project.id !== group.first.project.id
    ) {
      group.shared = true
      // Stable even as Tasks move between stands.
      if (groupOrder(place, group.first) < 0) group.first = place
    }
    groups.set(key, group)
    return group
  }
  for (const call of asks) groupOf({ project: call.project }).asks.push(call)
  for (const part of PARTS)
    for (const entry of parts[part] ?? []) {
      const group = groupOf(rootOf(entry.row))
      ;(group.parts[part] ??= []).push(entry)
    }
  return [...groups].sort(([, a], [, b]) => groupOrder(a.first, b.first))
}

/** A group's key: its Project's, another machine's after its name, and
 * one for every Thread with no Project. */
function groupKey({ project, host }: Place): string {
  if (project.scratch) return "project:none"
  return `project:${host === undefined ? "" : `${host}/`}${project.id}`
}

/** What a group's header names: its Project, and the other machine it
 * is on. The group of no Project names neither. */
export function placeOf({ project, host }: Place): {
  project?: ProjectSummary
  host?: string
} {
  if (project.scratch) return {}
  return { project, ...(host === undefined ? {} : { host }) }
}

/** The groups' order, by the first row of each: by name, Projects with
 * no Project's last; this machine's first, then the others by name. */
function groupOrder(a: Place, b: Place): number {
  return (
    Number(a.project.scratch) - Number(b.project.scratch) ||
    a.project.name.localeCompare(b.project.name) ||
    Number(a.host !== undefined) - Number(b.host !== undefined) ||
    (a.host ?? "").localeCompare(b.host ?? "") ||
    a.project.id.localeCompare(b.project.id)
  )
}
