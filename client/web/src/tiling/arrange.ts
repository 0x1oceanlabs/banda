/**
 * The workspaces as the engine keeps them, and the window's view of them
 * (ADR 0025, decision 1). The engine's `workspaces` module holds the
 * arrangement: which Panes, in which columns, on which workspaces, with
 * their widths. The window holds the view: the workspace on screen, each
 * one's focused column and each column's shown Pane, by their IDs. The
 * two make the `Workspaces` the window draws (`model.ts`).
 * What a change to the arrangement does to the view is the model's rule,
 * which the window runs (`engine.ts`'s `look`; ADR 0135, decision 9).
 *
 * A key still works out a move or a named place with `model.ts`; what
 * that puts where becomes one command. A Pane opened with no place named
 * goes where the engine says (`asking`; ADR 0110). The window draws each
 * command at once with the engine's own model
 * (`unheard.ts`, `engine.ts`), until the engine's event holds it. Pure, so plain tests
 * cover it.
 */
import {
  type CommandId,
  type Engine,
  type Event,
  notDone,
  type ProjectId,
  Refused,
} from "@banda/contract"
import type {
  Arranged,
  Changed,
  Named,
  Pane,
  Place,
  Via,
  View as Looking,
  Workspace as Kept,
} from "@banda/contract/workspaces"
import type { PaneState } from "@banda/ui/pane"
import type { Source } from "@banda/ui/hooks/use-live"
import {
  type Command,
  type Facts,
  look,
  refusalFor,
  type RowRefusal,
} from "./engine"
import {
  clamp,
  type Column,
  current,
  runOf,
  type Entry,
  entries,
  find,
  focused,
  type Gone,
  keepsPlace,
  NONE_GONE,
  samePane,
  type Workspace,
  type Workspaces,
} from "./model"

/**
 * What the Person looks at: the window's, never the engine's. The
 * workspace on screen, each workspace's focused column and each column's
 * shown Pane, by their IDs, and the Panes that had the focus before, are
 * the model's words (`platform/tiling/src/view.rs`), as what a change
 * does to them is its rule (ADR 0135, decision 9).
 */
export type View = Looking & {
  /** A Pane to focus, one just opened or moved: where the change put it. */
  want?: Want
}

/**
 * A Pane to focus: while the command that put it there waits for its fact
 * (`command`, `unheard.ts`), or once the arrangement stands past `after`
 * in the machine's log, as a window kept it before it drew its changes at
 * once, and an arrangement it moved over waits for still.
 */
export type Want = {
  pane: string
  command?: string
  after?: number
  /** The Thread the Pane wanted is put beside, once it stands (#3426). */
  beside?: string
}

export const NO_VIEW: View = { focus: {}, active: {} }

/**
 * The workspaces to draw: the engine's arrangement, as the view looks at
 * it. What `before` drew and is the same stays the same object, so a Pane
 * whose args did not change does not draw again.
 */
export function resolve(
  kept: readonly Kept[],
  view: View,
  before?: Workspaces,
  at = Infinity
): Workspaces {
  return resolved(kept, view, before, at).state
}

/** `resolve`, with the view that says what it drew, to look by next. */
export function resolved(
  kept: readonly Kept[],
  view: View,
  before?: Workspaces,
  at = Infinity
): { state: Workspaces; view: Looking } {
  const aim = at >= (view.want?.after ?? 0) ? view.want?.pane : undefined
  const shape = kept.map(({ id, columns }) => ({
    id,
    columns: columns.map(({ id, group, panes }) => ({
      id,
      ...(group !== undefined && { group }),
      panes: panes.map(({ id }) => ({ id })),
    })),
  }))
  // A Thread opened to stand beside another's is put there once it does.
  const host = aim === undefined ? undefined : view.want?.beside
  const putting = host
    ? { ...view, beside: [...(view.beside ?? []), { host, thread: aim! }] }
    : view
  const looked = look(shape, putting, aim)
  const was = known(before)
  const list = kept.map((workspace) => {
    const columns = workspace.columns.map((column) => {
      const panes = column.panes.map((pane) => {
        const next: Entry = {
          id: pane.id,
          project: pane.project,
          pane: { kind: pane.kind, args: pane.args as PaneState["args"] },
        }
        if (pane.by !== undefined) next.by = pane.by
        if (pane.height !== undefined) next.height = pane.height
        const old = was.entries.get(pane.id)
        return old && samePane(old, next) && old.height === next.height
          ? old
          : next
      })
      const next: Column = {
        id: column.id,
        entries: panes,
        active: looked.active[column.id]?.at ?? 0,
      }
      if (column.width !== undefined) next.width = column.width
      if (column.height !== undefined) next.height = column.height
      if (column.full) next.full = true
      if (looked.whole?.includes(column.id)) next.whole = true
      if (column.display !== undefined) next.display = column.display
      if (column.group !== undefined) next.group = column.group
      return same(was.columns.get(column.id), next)
    })
    const next: Workspace = {
      id: workspace.id,
      columns,
      focus: looked.focus[workspace.id]?.at ?? 0,
    }
    if (workspace.filled !== undefined) next.filled = workspace.filled
    if (workspace.project !== undefined) next.project = workspace.project
    const trail = looked.trail?.[workspace.id]
    if (trail) next.trail = trail
    const old = was.workspaces.get(workspace.id)
    if (workspace.closed !== undefined)
      next.closed = sameClosed(old?.closed, workspace.closed)
    return same(old, next)
  })
  const shows = looked.current?.at ?? 0
  const beside = sameBeside(before?.beside, looked.beside)
  const unchanged =
    before?.current === shows &&
    before.beside === beside &&
    before.list.length === list.length &&
    list.every((workspace, i) => workspace === before.list[i])
  const state = unchanged
    ? before
    : { list, current: shows, ...(beside && { beside }) }
  return { state, view: looked }
}

/** The view `state` shows; `want` stays until the arrangement, at `at`,
 * has shown it. */
export function viewOf(state: Workspaces, want?: Want, at = Infinity): View {
  const view: View = { focus: {}, active: {} }
  for (const workspace of state.list) {
    const column = workspace.columns[workspace.focus]
    if (column)
      view.focus[workspace.id] = { id: column.id, at: workspace.focus }
    for (const column of workspace.columns) {
      const entry = column.entries[column.active]
      if (entry) view.active[column.id] = { id: entry.id, at: column.active }
      if (column.whole) (view.whole ??= []).push(column.id)
    }
  }
  const workspace = state.list[state.current]
  if (workspace) view.current = { id: workspace.id, at: state.current }
  if (state.beside?.length) view.beside = [...state.beside]
  const shown = entries(state).some((entry) => entry.id === want?.pane)
  if (want && (at < (want.after ?? 0) || !shown)) view.want = want
  return view
}

/** The pairs `look` kept, as `was` had them when they are the same, so a
 * card that reads them is not drawn again; none for none. */
function sameBeside(
  was: Workspaces["beside"],
  now: Workspaces["beside"]
): Workspaces["beside"] {
  if (!now?.length) return undefined
  const same =
    was?.length === now.length &&
    now.every(
      (one, i) => one.host === was[i].host && one.thread === was[i].thread
    )
  return same ? was : now
}

function known(state: Workspaces | undefined) {
  const workspaces = new Map<string, Workspace>()
  const columns = new Map<string, Column>()
  const panes = new Map<string, Entry>()
  for (const workspace of state?.list ?? []) {
    workspaces.set(workspace.id, workspace)
    for (const column of workspace.columns) {
      columns.set(column.id, column)
      for (const entry of column.entries) panes.set(entry.id, entry)
    }
  }
  return { workspaces, columns, entries: panes }
}

/** Whether two Panes said they show the same, or both none. */
export function sameNamed(a: Named | undefined, b: Named | undefined): boolean {
  return a?.title === b?.title && a?.detail === b?.detail && a?.ends === b?.ends
}

/** `old` when it says what `next` does: what the engine keeps of a
 * closed Pane comes anew with every arrangement, alike or not. */
function sameClosed(
  old: Workspace["closed"],
  next: NonNullable<Workspace["closed"]>
): NonNullable<Workspace["closed"]> {
  return old && JSON.stringify(old) === JSON.stringify(next) ? old : next
}

/** `old` when it holds what `next` does, so it draws as it was. */
function same<T extends object>(old: T | undefined, next: T): T {
  if (!old) return next
  const a = old as Record<string, unknown>
  const b = next as Record<string, unknown>
  const keys = new Set([...Object.keys(a), ...Object.keys(b)])
  for (const key of keys) if (!alike(a[key], b[key])) return next
  return old
}

function alike(a: unknown, b: unknown): boolean {
  if (a === b) return true
  return (
    Array.isArray(a) &&
    Array.isArray(b) &&
    a.length === b.length &&
    a.every((item, i) => item === b[i])
  )
}

/**
 * The args Panes asked for that the arrangement may not show yet, by the
 * Panes' IDs. A Pane works its next args out of the ones it drew, as it
 * did when the window kept them, so they are drawn at once, and until
 * the log stands at `until`: their event's place, once the engine said
 * it, `Infinity` before.
 */
export type Asked = Record<string, { args: unknown; until: number }>

/** `kept` with the args asked for, and of these the ones still ahead of
 * the log's place `at`. */
export function withAsked(
  kept: Kept[],
  asked: Asked,
  at: number
): { kept: Kept[]; asked: Asked } {
  const ahead = Object.fromEntries(
    Object.entries(asked).filter(([, one]) => one.until > at)
  )
  return { kept: withArgs(kept, (pane) => ahead[pane]?.args), asked: ahead }
}

/** `kept` with the args `argsOf` gives its Panes; what it gives none of
 * stays the same object. */
function withArgs(kept: Kept[], argsOf: (pane: string) => unknown): Kept[] {
  return withPanes(kept, (pane) => {
    const args = argsOf(pane.id)
    return args === undefined ? pane : { ...pane, args: args as Pane["args"] }
  })
}

/** `kept` with each Pane as `change` gives it; what it gives back as it
 * is stays the same object. */
function withPanes(kept: Kept[], change: (pane: Pane) => Pane): Kept[] {
  const column = (one: Kept["columns"][number]) => {
    const panes = sameOr(one.panes, one.panes.map(change))
    return panes === one.panes ? one : { ...one, panes }
  }
  return sameOr(
    kept,
    kept.map((workspace) => {
      const columns = sameOr(workspace.columns, workspace.columns.map(column))
      return columns === workspace.columns
        ? workspace
        : { ...workspace, columns }
    })
  )
}

/** `old` when `next` holds the same items, so it stays the same object. */
function sameOr<T>(old: T[], next: T[]): T[] {
  return alike(old, next) ? old : next
}

/** This device's arrangement read once, then kept current by the
 * module's events of it. */
export function arrangedSource(engine: Engine): Source<Arranged> {
  return {
    read: () => engine.call("workspaces.list", {}),
    filter: { module: "workspaces" },
    apply: applyChange,
  }
}

/** The workspaces' facts that are no change of an arrangement. */
const SAID_FOR_OTHERS = new Set(["pane.asked", "pane.shown", "pane.left"])

export function applyChange(state: Arranged, event: Event): Arranged {
  // That an Agent asked for a Pane is said for other machines' windows
  // (ADR 0120, decision 6), and where each Pane stands for what lets go
  // of what it shows (P1-8): neither changes this arrangement.
  if (SAID_FOR_OTHERS.has(event.kind)) return { ...state, at: event.seq }
  const changed = event.payload as Changed
  // The arrangement is each device's (ADR 0127, decision 3): the engine
  // names whose it read here and whose each change is, none for its
  // machine's own window's. Another device's changes nothing here.
  if (changed.device !== state.device) return { ...state, at: event.seq }
  // What is set aside changes only as the workspaces are set aside or
  // come back (ADR 0039, decision 2).
  const aside = "aside" in changed ? changed.aside : state.aside
  if ("workspaces" in changed) {
    return { ...state, at: event.seq, workspaces: changed.workspaces, aside }
  }
  // What a Pane said it shows: none, and it is its kind's again.
  if ("named" in changed) {
    const { pane: id, named } = changed
    const workspaces = withPanes(state.workspaces, (pane) =>
      pane.id === id ? { ...pane, named: named ?? undefined } : pane
    )
    return { ...state, at: event.seq, workspaces, aside }
  }
  const workspaces = withArgs(state.workspaces, (pane) =>
    pane === changed.pane ? changed.args : undefined
  )
  return { ...state, at: event.seq, workspaces, aside }
}

/** The arrangement a window kept, for the engine to take (decision 2),
 * and the one it draws, as the engine keeps one, for the engine's model
 * to answer over. */
export function keptOf(state: Workspaces): Kept[] {
  return state.list.map((workspace) => ({
    id: workspace.id,
    columns: workspace.columns.map((column) => ({
      id: column.id,
      panes: column.entries.map((entry) => ({
        id: entry.id,
        project: entry.project,
        kind: entry.pane.kind,
        args: entry.pane.args,
        ...(entry.by !== undefined && { by: entry.by }),
        ...(entry.height !== undefined && { height: entry.height }),
      })),
      ...(column.width !== undefined && { width: column.width }),
      ...(column.height !== undefined && { height: column.height }),
      full: column.full === true,
      ...(column.display !== undefined && { display: column.display }),
      ...(column.group !== undefined && { group: column.group }),
    })),
    ...(workspace.filled !== undefined && { filled: workspace.filled }),
    ...(workspace.project !== undefined && { project: workspace.project }),
    ...(workspace.closed !== undefined && { closed: workspace.closed }),
  }))
}

/** A change for the engine to make, and the Pane to focus once it shows
 * it; a Pane opened is focused by the ID the engine gives it, unless
 * `focus` is false. One the engine refuses is logged, unless `refused`
 * says it otherwise. */
export type Plan = {
  command: Command
  want?: string
  /** The Thread it opens is put beside this one's, once it stands. */
  beside?: string
  focus?: false
  refused?: (error: unknown) => void
}

/** A change the engine refused is logged: the window draws what it says.
 * One whose answer was lost may have run: its fact draws it, if it did. */
export function logged(error: unknown): void {
  if (notDone(error)?.outcome === "may_have_run")
    console.warn("A change of the workspaces may have run:", error)
  else console.warn("The workspaces did not change:", error)
}

/**
 * `plan`, a move or a Pane brought, as the row may refuse it (ADR 0102,
 * decision 6). The engine decides (ADR 0110, decision 8): the plan goes to
 * it all the same, and once it refuses, `say` words why, by what its
 * rule foresaw over `before` by `facts`. One foreseen refused
 * leaves the view where it is. Any other refusal is logged, as ever.
 */
export function refusable(
  before: Workspaces,
  plan: Plan,
  facts: Facts,
  say: (refused: RowRefusal) => void
): Plan {
  const foreseen = refusalFor(keptOf(before), plan.command, facts)
  if (!foreseen) return plan
  return {
    ...plan,
    focus: false,
    refused: (error) => {
      const row = error instanceof Refused && error.refusal.code === "conflict"
      if (row) say(foreseen)
      else logged(error)
    },
  }
}

/**
 * What a change of the workspaces comes to: the view alone, as the
 * workspaces the window shows next, or a plan for the engine, which
 * arranges them (ADR 0025, decision 1); nothing when nothing changes.
 */
export type Step = Workspaces | Plan | undefined

/** A change of the workspaces, worked out from those the last one drew. */
export type Change = (workspaces: Workspaces) => Step

type Spot = { workspace: Workspace; column: Column; c: number; e: number }

function spotOf(state: Workspaces, id: string): Spot | undefined {
  const at = find(state, id)
  if (!at) return undefined
  const workspace = state.list[at.workspace]
  const column = workspace.columns[at.column]
  return { workspace, column, c: at.column, e: at.entry }
}

/** A column by its ID, on whichever workspace, and its index there. */
function columnOf(state: Workspaces, id: string | undefined) {
  for (const workspace of state.list) {
    const index = workspace.columns.findIndex((column) => column.id === id)
    if (index >= 0)
      return { workspace, column: workspace.columns[index], index }
  }
  return undefined
}

/**
 * Where an entry stands in `next`, as the engine names a place: counted
 * as if it had left its own already, as the engine counts.
 */
function placeIn(spot: Spot): Place {
  return spot.column.entries.length === 1
    ? { to: "column", workspace: spot.workspace.id, index: spot.c }
    : { to: "stack", column: spot.column.id, index: spot.e }
}

/**
 * The Pane `next` shows that `before` did not, as a command to open it
 * where `next` has it, the place its caller named, or at `place`, as the
 * engine names one the window only foresees: a Group's (ADR 0065); none
 * when it was shown already, and only the view changes. `grouped`, its column is
 * a Group from its opening: the one it goes into, else its own. `brought`,
 * the Person brings it to that place, as a Pane moved there, which the
 * engine refuses as it does a move (ADR 0102, decision 6).
 */
export function opened(
  before: Workspaces,
  next: Workspaces,
  {
    place,
    grouped,
    brought,
  }: { place?: Place; grouped?: boolean; brought?: boolean } = {}
): Plan | undefined {
  const known = new Set(entries(before).map((entry) => entry.id))
  const entry = entries(next).find((other) => !known.has(other.id))
  const spot = entry && spotOf(next, entry.id)
  if (!entry || !spot) return undefined
  const shows = {
    project: entry.project,
    kind: entry.pane.kind,
    args: entry.pane.args,
    ...(grouped && { grouped }),
  }
  // In the place of a Pane that left: the one that stood there before.
  const was = columnOf(before, spot.column.id)?.column.entries[spot.e]
  if (was && !spotOf(next, was.id)) {
    return {
      command: {
        method: "workspaces.open",
        params: { ...shows, instead: was.id },
      },
    }
  }
  const width = spot.column.entries.length === 1 ? spot.column.width : undefined
  return {
    command: {
      method: "workspaces.open",
      // The window shows it anew, though another tile shows the same.
      params: {
        ...shows,
        again: true,
        place: place ?? placeIn(spot),
        ...(brought && { brought }),
        ...(width !== undefined && { width }),
      },
    },
  }
}

/**
 * A Pane to open where the engine places it (ADR 0110, decision 3): the
 * command says what is wanted and where the Person is, the Pane in front,
 * or `from` when another opens it, and the workspace on screen, never a
 * place. `instead`, it shows what that Pane showed, in another Project:
 * the engine has it take that Pane's place, or open where the Flow says
 * while that Pane leaves. `agents`, it is opened for an Agent; `scratch`,
 * its Project is of no Project, which the engine takes of another
 * machine's alone; `focus` false, it takes none.
 */
export function asking(
  state: Workspaces,
  { project, pane }: { project: ProjectId; pane: PaneState },
  how: {
    from?: string
    instead?: string
    grouped?: boolean
    agents?: boolean
    scratch?: boolean
    via?: Via
    focus?: boolean
  } = {}
): Plan {
  const from = how.from ?? focused(state)?.id
  const on = current(state).id
  return {
    command: {
      method: "workspaces.open",
      params: {
        project,
        kind: pane.kind,
        args: pane.args,
        ...(how.grouped && { grouped: true }),
        ...(how.instead !== undefined
          ? { instead: how.instead, moved: true }
          : // The window shows it anew, though another tile shows the same.
            { again: true, ...(from && { from }), ...(on && { on }) }),
        ...(how.agents && { agents: true }),
        ...(how.scratch && { scratch: true }),
        ...(how.via && { via: how.via }),
      },
    },
    ...(how.focus === false && { focus: false }),
  }
}

/** Moves `pane` to where `next` has `as`, its stand-in there when `next`
 * shows it anew, and focuses it. */
export function moved(
  next: Workspaces,
  pane: string,
  as: string = pane
): Plan | undefined {
  const spot = spotOf(next, as)
  if (!spot) return undefined
  return {
    command: {
      method: "workspaces.move_pane",
      params: { pane, place: placeIn(spot) },
    },
    want: pane,
  }
}

/** Moves a column to where `next` has it; in a Group, the whole Group,
 * to where `next` has its first column (ADR 0065). */
export function columnMoved(
  next: Workspaces,
  column: string
): Plan | undefined {
  const at = columnOf(next, column)
  if (!at) return undefined
  if (at.column.group === undefined) {
    return columnTo(column, at.workspace.id, at.index)
  }
  const { start } = runOf(at.workspace.columns, at.index)
  return {
    command: {
      method: "workspaces.move_group",
      params: { column, workspace: at.workspace.id, index: start },
    },
  }
}

/** Moves a column alone to `index` of a workspace, counted as if it had
 * left its place. */
export function columnTo(
  column: string,
  workspace: string,
  index: number
): Plan {
  return {
    command: {
      method: "workspaces.move_column",
      params: { column, workspace, index },
    },
  }
}

/** Moves the workspace on screen one up or down, as niri's
 * `move-workspace-up`, and stays on it; nothing when it would not move,
 * as the engine keeps the empty one at the bottom there. */
export function workspaceMoved(
  state: Workspaces,
  by: 1 | -1
): Plan | undefined {
  const last = state.list.length - 1
  const index = clamp(state.current + by, last)
  if (state.current === last || index === state.current) return undefined
  return workspaceTo(state.list[state.current].id, index)
}

/** Moves a workspace to `index` from the top, counted as if it had left
 * its place: one dragged by its number in the overview. */
export function workspaceTo(workspace: string, index: number): Plan {
  return {
    command: {
      method: "workspaces.move_workspace",
      params: { workspace, index },
    },
  }
}

/** What changed of the focused column, its width, the whole screen, how
 * it shows its Panes or its Panes' heights, as a command. */
export function resized(
  before: Workspaces,
  next: Workspaces
): Plan | undefined {
  const workspace = current(before)
  const was = workspace.columns[workspace.focus]
  const now = columnOf(next, was?.id)?.column
  if (!was || !now) return undefined
  const column = was.id
  if (now.width !== was.width) {
    return {
      command: {
        method: "workspaces.size",
        params: {
          column,
          ...(now.width !== undefined && { width: now.width }),
        },
      },
    }
  }
  if (now.full !== was.full) {
    return {
      command: {
        method: "workspaces.maximize",
        params: { column, full: now.full === true },
      },
    }
  }
  if (now.display !== was.display) {
    return {
      command: {
        method: "workspaces.display",
        params: {
          column,
          ...(now.display !== undefined && { display: now.display }),
        },
      },
    }
  }
  const changed = now.entries.find(
    (entry, e) => entry.height !== was.entries[e]?.height
  )
  if (!changed) return undefined
  if (now.entries.every((entry) => entry.height === undefined)) {
    return { command: { method: "workspaces.even", params: { column } } }
  }
  return {
    command: {
      method: "workspaces.height",
      params: {
        pane: changed.id,
        ...(changed.height !== undefined && { height: changed.height }),
      },
    },
  }
}

/**
 * Lets the empty workspaces go that the Person no longer looks at, as
 * niri does, once the window has left them; none when there are none.
 * One that `keepsPlace` stays: a Project's, in the row and solo, but when
 * its Project is one of `gone` (ADR 0102, decision 2).
 */
export function tidied(
  state: Workspaces,
  gone: Gone = NONE_GONE,
  strict = true
): Command | undefined {
  const last = state.list.length - 1
  const kept = (workspace: Workspace) => keepsPlace(workspace, gone, strict)
  const empty = state.list.some(
    (workspace, i) =>
      workspace.columns.length === 0 &&
      i !== state.current &&
      i !== last &&
      !kept(workspace)
  )
  if (!empty) return undefined
  const keep = state.list[state.current]?.id
  const projects = state.list
    .filter(kept)
    .map((workspace) => workspace.project!)
  return {
    method: "workspaces.tidy",
    params: { keep, ...(projects.length > 0 && { projects }) },
  }
}

/**
 * The tidy a window sends by itself, as the Person leaves an empty
 * workspace: `tidied`, and none from a window that is not in front (ADR
 * 0087, decision 10; ADR 0127, decision 3). Each window keeps the
 * workspace it shows, so one behind would take away the empty workspace
 * the Person looks at in another window of its device, which shares its
 * arrangement. Another device's arrangement is its own, and no tidy
 * reaches it. Back in front, it tidies then.
 */
export function tidiedInFront(
  state: Workspaces,
  front: boolean,
  gone?: Gone,
  strict?: boolean
): Command | undefined {
  return front ? tidied(state, gone, strict) : undefined
}

/** Where workspace `id` stands, when the Person may close it: it is
 * empty, and not the empty one at the bottom. */
export function closableAt(state: Workspaces, id: string): number | undefined {
  const at = state.list.findIndex((workspace) => workspace.id === id)
  const workspace = state.list[at]
  return workspace?.columns.length === 0 && at !== state.list.length - 1
    ? at
    : undefined
}

/**
 * Lets the empty workspace `id` go, as the Person closes it, a Project's
 * too: tidied, with its Project counted gone. The Project's next Thread
 * makes its workspace again at the end (ADR 0102, decision 2). The window
 * stays on the one it shows, so it leaves `id` first; none while it is on
 * it, or `id` is not `closableAt`.
 */
export function closingWorkspace(
  state: Workspaces,
  id: string
): Command | undefined {
  const at = closableAt(state, id)
  if (at === undefined || at === state.current) return undefined
  const { project } = state.list[at]
  return tidied(state, (other) => other === project)
}

/**
 * Runs a command on this machine's workspaces, in no Project, under `id`
 * when given: what it makes takes IDs derived from it (`seeded`). Its
 * answer comes with its place in the machine's log (ADR 0082, decision 4).
 */
export function send(
  engine: Engine,
  command: Command,
  id?: CommandId
): Promise<{ answer: { pane?: string }; at: number | null }> {
  const { method, params } = command
  return engine.commandAt(method, params as never, undefined, id)
}
