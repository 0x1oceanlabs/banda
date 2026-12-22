import { useEffect } from "react"
import type { JsonValue, ProjectId, ProjectSummary } from "@banda/contract"
import type { Listed } from "@banda/ui/pane"
import { itemIn, type Moved, type Stores } from "../calls/stores"
import { copyOf, kindOf, leads, showsOf } from "../registry"
import type { Change, Plan } from "../tiling/arrange"
import { entries, find, focused, runOf, type Workspaces } from "../tiling/model"
import type { Placing } from "../tiling/opening"
import type { useTiling } from "../tiling/useTiling"
import type { useDrawer } from "./Drawer"
import { useMadeGoesHome } from "./made"
import { useRemovedPanes } from "./removed"

type Tiling = ReturnType<typeof useTiling>
type Drawer = Pick<ReturnType<typeof useDrawer>, "drawn" | "close">

/** How long the Window waits for the Project a thing moved to to list
 * it, in ms: past it, as for a machine this device has not joined, the
 * Panes stay as they are. */
export const WAIT = 60_000

/** The Panes follow what they show: one of no Project made a Project's
 * goes to its workspace (`made.ts`), a Task that moved to another Project
 * takes its Group along, and those of a Project removed close
 * (`removed.ts`). */
export function usePanesFollow(
  projects: readonly ProjectSummary[],
  stores: Stores,
  placing: Placing,
  tiling: Pick<Tiling, "workspaces" | "change" | "ready">,
  away: ReadonlySet<string>,
  drawer: Drawer
): void {
  const { change, ready } = tiling
  useMadeGoesHome(projects, placing, change)
  useMovedFollow(stores, placing, change, ready)
  useRemovedPanes(tiling, away, drawer)
}

/**
 * A Task that moved to another Project takes the Panes beside it along
 * (ADR 0150, decisions 6 to 8). Its Project's Watch says it left
 * (`Report.left`); once the Project it went to lists it, the Window asks
 * its own engine to put its Group again there, `workspaces.follow`: the
 * engine places, and the Window only says what each Pane shows there, as
 * its kind answers (`PaneKind.moved`). Every window that shows the Task
 * does, each for its own arrangement, and the engine changes it once.
 */
function useMovedFollow(
  stores: Stores,
  placing: Placing,
  change: (how: Change) => unknown,
  ready: boolean
): void {
  useEffect(() => {
    // What it heard waits for the workspaces to be read.
    if (!ready) return
    let wait: ReturnType<typeof setTimeout> | undefined
    let looking = false
    const look = () => {
      // Taking what it followed out of the store tells it again.
      if (looking) return
      looking = true
      clearTimeout(wait)
      const now = Date.now()
      const still: Moved[] = []
      const all = stores.moved.get()
      for (const one of all) {
        const moved = { ...one, to: wentOn(all, one) }
        const there = itemIn(stores.items.get(), moved.to, moved.item)
        if (there) void change((w) => following(w, moved, there, placing, all))
        else if (now - moved.heard < WAIT) still.push(one)
      }
      if (still.length !== stores.moved.get().length) stores.moved.set(still)
      // One never listed there is let go, with nothing else to wake this.
      const oldest = Math.min(...still.map((moved) => moved.heard))
      if (still.length > 0) wait = setTimeout(look, oldest + WAIT - now)
      looking = false
    }
    const stops = [stores.moved.subscribe(look), stores.items.subscribe(look)]
    look()
    return () => {
      clearTimeout(wait)
      for (const stop of stops) stop()
    }
  }, [stores, placing, change, ready])
}

/**
 * `args` in `copy`, the Copy a moved Task works in there, or in none: the
 * Window says it, by the `copy` arg, whatever the kind's own said.
 */
function inCopy(args: object, copy: string | undefined): JsonValue {
  const there: Record<string, unknown> = { ...args }
  delete there.copy
  return { ...there, ...(copy !== undefined && { copy }) } as JsonValue
}

/**
 * The Project `moved` is in now, as `all` the Window heard says: one
 * that moved on from where it went, while this window was closed, is
 * followed to where it stopped.
 */
export function wentOn(
  all: readonly Pick<Moved, "item" | "from" | "to">[],
  moved: Pick<Moved, "item" | "from" | "to">
): ProjectId {
  const seen = new Set<ProjectId>([moved.from])
  let to = moved.to
  for (;;) {
    seen.add(to)
    const next = all.find((one) => one.item === moved.item && one.from === to)
    // Back where it was: it is where the last one that names it says.
    if (!next || seen.has(next.to)) return to
    to = next.to
  }
}

/**
 * What to ask the engine once `moved` is listed `there`, in the Project
 * it went to: none when no Pane shows it where it was, as in a window
 * that followed already. Its own Pane keeps what the Person set on it,
 * and shows the Task as that Project lists it; each Pane of its Group
 * that was the Project's it left shows what its kind says, in the Copy
 * the Task works in there (`Listed.copy`), or closes; a kind that says
 * nothing is not named, and stays.
 */
export function following(
  workspaces: Workspaces,
  moved: Pick<Moved, "item" | "from" | "to">,
  there: Pick<Listed, "pane" | "copy">,
  { scratch }: Pick<Placing, "scratch">,
  left: readonly Pick<Moved, "item" | "from" | "to">[] = []
): Plan | undefined {
  const all = entries(workspaces)
  const lead = all.find(
    (entry) =>
      entry.project === moved.from &&
      leads(entry) &&
      showsOf(entry.pane) === moved.item
  )
  const at = lead && find(workspaces, lead.id)
  if (!lead || !at || !there.pane) return undefined
  const columns = workspaces.list[at.workspace].columns
  const { start, end } = runOf(columns, at.column)
  const copy = there.copy ?? copyOf(there.pane) ?? undefined
  const wentAlong = (item: string) =>
    left.some(
      (one) =>
        one.item === item &&
        one.from === moved.from &&
        // A hidden tab's earlier moves may still be waiting for a row.
        // On a return trip a direct match ends here, before those moves.
        (one.to === moved.to || wentOn(left, one) === moved.to)
    )
  const panes = columns
    .slice(start, end)
    .flatMap((column) => column.entries)
    .filter((entry) => entry !== lead && entry.project === moved.from)
    .flatMap((entry) => {
      const says = kindOf(entry.pane.kind)?.moved
      if (!says) return []
      const args = says(entry.pane.args, wentAlong)
      // This one stays, as its kind says.
      if (args === undefined) return []
      return [
        args === null
          ? { pane: entry.id, close: true }
          : { pane: entry.id, args: inCopy(args, copy) },
      ]
    })
  // As Arrange names them: the Projects that have a workspace of their
  // own, and the kinds that lead a Group.
  const named = new Set<ProjectId>([
    ...all.map((entry) => entry.project),
    moved.to,
  ])
  const kinds = new Set(all.filter(leads).map((entry) => entry.pane.kind))
  return {
    command: {
      method: "workspaces.follow",
      params: {
        thread: moved.item,
        from: moved.from,
        to: moved.to,
        args: { ...lead.pane.args, ...there.pane.args },
        panes,
        projects: [...named].filter((project) => !scratch(project)),
        leads: [...kinds],
      },
    },
    // The Pane in front stays in front, where it is put.
    want: focused(workspaces)?.id,
  }
}
