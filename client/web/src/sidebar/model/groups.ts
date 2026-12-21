/** Partition active Tasks without changing their identity, machine or order. */
import type { ProjectSummary } from "@banda/contract"
import type { MarkState } from "@banda/ui/lib/mark-state"
import type { Entry, ProjectCall } from "./inbox"
import { type Elsewhere, type Row, itemKey, liveWork, pieceKey } from "./rows"

/** The Inbox's parts, in their order (decision 3). */
const PARTS = ["turn", "open", "working"] as const
type Part = (typeof PARTS)[number]
export type Parts = Partial<Record<Part, Entry[]>>

/** A card to bring into view, even inside a folded group or a cut family. */
export type Target = { group: string; key: string; parent?: string }
export type Jumps = Partial<Record<"inbox" | "working", Target>>

/** What the bar counts, even when only the Task's Arc is visible. */
export function jumpFor(row: Row): keyof Jumps | undefined {
  if (row.stand === "turn" && !row.listed.stands?.quiet) return "inbox"
  if (liveWork(row)) return "working"
}

export type Catalog = {
  projects: readonly ProjectSummary[]
  elsewhere: readonly Elsewhere[]
}

/** A folder stays on its own machine, even under a shared heading. */
export type Folder = Pick<Row, "project" | "host"> & {
  named?: Elsewhere["named"]
  offline?: true
  first?: Target
}

export const projectCard = ({ project }: ProjectCall) =>
  `project-card:${project.id}`

function projectTarget(call: ProjectCall, origin: boolean): Target {
  return {
    group: groupKey(call, origin),
    key: pieceKey(undefined, projectCard(call)),
  }
}

/** Where the bar and each folder take the pick, in Inbox order, before
 * folding. Pinned Tasks keep their own section. */
export function linksOf(
  visible: readonly Entry[],
  asks: readonly ProjectCall[],
  origin: boolean,
  rootOf: (row: Row) => Row,
  {
    pinned,
    cut,
    viaArc,
  }: {
    pinned: string
    cut: ReadonlyMap<string, string>
    viaArc: Jumps
  }
) {
  const first = new Map<string, Target>()
  const target = (row: Row): Target => {
    const key = itemKey(row)
    const group =
      row.listed.pinned !== undefined ? pinned : groupKey(rootOf(row), origin)
    const parent = cut.get(key)
    return { group, key, ...(parent && { parent }) }
  }
  const jumps: Jumps = {}
  let fallback: Target | undefined
  if (asks[0]) jumps.inbox = projectTarget(asks[0], origin)
  for (const { row } of visible) {
    const id = groupKey(row, false)
    if (!first.has(id)) first.set(id, target(row))
    const tab = jumpFor(row)
    if (tab) jumps[tab] ??= target(row)
    else if (row.stand === "open" || row.stand === "turn")
      fallback ??= target(row)
  }
  jumps.inbox ??= viaArc.inbox ?? fallback
  jumps.working ??= viaArc.working
  return { first, target, jumps, origin }
}

type Group = {
  first: Folder
  folders: Folder[]
  parts: Parts
  asks: ProjectCall[]
}

export type Summary = {
  total: number
  failed: number
  asking: number
  done: number
  shared: boolean
  folders: readonly Folder[]
  first: Partial<Record<"failed" | "asking" | "done" | "working", Target>>
}

/** Folded counts and their destinations use the same looks, including
 * the Project cards at the start of Your turn. */
export function summaryOf(
  group: Group,
  looks: readonly MarkState[],
  links: ReturnType<typeof linksOf>,
  folded: boolean
): Summary {
  const { turn = [], open = [], working = [] } = group.parts
  const first: Summary["first"] = {}
  const counts = { failed: 0, asking: 0, done: 0 }
  for (const [index, look] of looks.entries()) {
    if (look !== "failed" && look !== "asking" && look !== "done") continue
    counts[look]++
    if (folded && !first[look]) {
      const call = group.asks[index]
      first[look] = call
        ? projectTarget(call, links.origin)
        : links.target(turn[index - group.asks.length]!.row)
    }
  }
  if (folded) {
    const busy = working.find(({ row }) => liveWork(row))
    if (busy) first.working = links.target(busy.row)
  }
  return {
    ...counts,
    total: looks.length + open.length + working.length,
    shared: group.folders.length > 1,
    folders: group.folders,
    first,
  }
}

export function groupsOf(
  parts: Parts,
  rootOf: (row: Row) => Row,
  asks: readonly ProjectCall[],
  catalog?: Catalog,
  links?: ReturnType<typeof linksOf>
) {
  const origin = links?.origin ?? false
  const groups = new Map<string, Group>()
  const groupOf = (place: Folder): Group => {
    const key = groupKey(place, origin)
    let group = groups.get(key)
    if (!group) {
      group = { first: place, folders: [], parts: {}, asks: [] }
      groups.set(key, group)
    }
    return group
  }
  for (const call of asks) groupOf({ project: call.project }).asks.push(call)
  for (const part of PARTS)
    for (const entry of parts[part] ?? []) {
      const root = rootOf(entry.row)
      const group = groupOf(root)
      ;(group.parts[part] ??= []).push(entry)
    }
  // Only active groups get a header. Choose its sign and name from all
  // registered folders so pinning or putting a Task off cannot rename it.
  if (catalog && links) {
    const add = (place: Folder) => {
      if (place.project.scratch || place.project.archived) return
      const group = groups.get(groupKey(place, origin))
      if (!group) return
      const task = links.first.get(groupKey(place, false))
      group.folders.push(task ? { ...place, first: task } : place)
    }
    for (const project of catalog.projects) add({ project })
    for (const host of catalog.elsewhere)
      for (const project of host.projects)
        add({
          project,
          host: host.name,
          named: host.named,
          ...(host.away !== undefined && { offline: true }),
        })
    for (const group of groups.values()) {
      group.folders.sort(folderOrder)
      group.first = group.folders[0] ?? group.first
    }
  }
  return [...groups].sort(([, a], [, b]) => groupOrder(a.first, b.first))
}

/** A group's key stays the same when one of its folders stops working. */
function groupKey({ project, host }: Folder, origin: boolean): string {
  if (project.scratch) return "project:none"
  if (origin && project.source) return "source:" + project.source
  return `project:${host === undefined ? "" : `${host}/`}${project.id}`
}

/** What a group's header names: its Project, and the other machine it
 * is on. The group of no Project names neither. */
export function placeOf({ project, host }: Folder): {
  project?: ProjectSummary
  host?: string
} {
  if (project.scratch) return {}
  return { project, ...(host === undefined ? {} : { host }) }
}

/** Prefer this machine, then a stable Project id within each machine. */
function folderOrder(a: Folder, b: Folder): number {
  return (
    Number(a.host !== undefined) - Number(b.host !== undefined) ||
    (a.host ?? "").localeCompare(b.host ?? "") ||
    a.project.id.localeCompare(b.project.id)
  )
}

/** Groups by name, with No Project last. */
function groupOrder(a: Folder, b: Folder): number {
  return (
    Number(a.project.scratch) - Number(b.project.scratch) ||
    a.project.name.localeCompare(b.project.name) ||
    folderOrder(a, b)
  )
}
