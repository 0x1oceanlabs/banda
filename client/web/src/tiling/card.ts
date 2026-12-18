/**
 * What the new window's one card shows (#2742, rows 35 and 37; ADR 0188):
 * the Group the focus is in, as the engine arranged it (ADR 0065, ADR
 * 0134). Its Thread stands at the left, the Agent's column; every other
 * Pane of the Group is a tab at the right, in one tile or two (row 39),
 * one in front of each, and the Thread this device put beside it, last of
 * the upper (row 96; `besideIn`). A pure reader of
 * the Tiling's workspace: it places nothing, and keeps nothing. The card
 * draws by it (`next/Card.tsx`).
 */
import type { Columns } from "@banda/contract/look"
import type { Closed, Place } from "@banda/contract/workspaces"
import { magnetOf } from "@banda/ui/lib/borders"
import type { Args } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import type { Plan } from "./arrange"
import type {
  Column,
  Direction,
  Entry,
  Identity,
  Workspace,
  Workspaces,
} from "./model"
import {
  current,
  entries,
  find,
  focusEntry,
  focused,
  focusedColumn,
  nextStep,
  runOf,
  samePane,
  share,
  type Width,
} from "./model"
import { fitting, widthFor } from "./sizing"

/** The Agent's column at its least, in rem, as `--agent-width` has it
 * (`next/Card.test.ts` holds the two together). */
export const AGENT_LEAST = 21.25
/** The side panel at its least beside the Agent, in rem (row 52). */
export const PANEL_LEAST = 20
/** A tile of the split panel at its least under its tabs, in rem. */
export const TILE_LEAST = 8

/** A tile of the side panel: its tabs in their order, and which of them
 * is in front. */
export type CardTile = { panes: readonly Entry[]; front: number }

type InCard = {
  /** The Group's Thread, its Agent's column: the Pane that leads it.
   * None for a Pane in no Group, which stands alone, and where the card
   * has room for one side only: there it is the first tab. */
  thread?: Entry
  /** The Group's Thread wherever it stands, at the left or as the first
   * tab: its Agent's head, which has no close, as a Task has none. */
  lead?: Entry
  /** The other Panes, in the columns' order: the card's tabs. The Thread
   * beside stands after the upper tile's. */
  panes: readonly Entry[]
  /** The panel's tiles, the upper first: the Group's first column beside
   * the Thread's, and in the lower every column after it (row 39). One
   * where the card has no Thread at the left, and none with no Pane. */
  tiles: readonly CardTile[]
  /** The Thread this device put beside the Group's, its last tab. */
  beside?: Entry
  /** Which of `panes` is in front: the one in focus, else the one its
   * column shows. */
  front: number
  /** The Pane that has the focus. */
  focus: string | undefined
  /** The side that has the card whole, where it has two: the column the
   * focus is in is `whole`, what this device looks at (`View.whole`; the
   * model's `look` keeps it while the focus stays there). `agent`: the
   * Person hid the side panel, and a Pane an Agent opens since stays
   * behind it (#2742, row 38); `panel`: it has the whole card. */
  whole?: "agent" | "panel"
  /** The Thread's column, where the two sides are two columns. None
   * where they share one, as the Person may have stacked them in the old
   * window: one column cannot say which side has the card, and has no
   * width of the Agent's alone. With the panel in two tiles, the upper
   * one's column too, which keeps their heights (#4201). */
  columns?: { thread: string; upper?: string }
  /** The share of the card the Agent's column has, as the Person sized
   * the Thread's column (`workspaces.size`); none for the look's own, as
   * where the two sides are not two columns. */
  width?: number
  /** The share of the split panel's height the upper tile has, as the
   * Person sized it (`workspaces.tile_height`); none for half. */
  height?: number
}

/**
 * What the card shows of `workspace`; none while it holds no Pane.
 * `leads` says a Pane is a Group's lead, its Agent's Thread, by its kind
 * (`leads` of the registry), so the side a Pane stands on does not wait
 * for what an App lists. With room for `one` side only, every Pane is a
 * tab, the Thread first. `beside` is the Thread this device put beside
 * the Group's, `on` whether the focus is on it (`besideIn`).
 */
export function cardOf(
  workspace: Workspace,
  leads: (entry: Entry) => boolean,
  one = false,
  { beside, on }: Omit<Shown, "workspace"> = {}
): InCard | undefined {
  const { columns } = workspace
  const at = columns[workspace.focus]
  if (at === undefined) return undefined
  const { start, end } = runOf(columns, workspace.focus)
  const run = columns.slice(start, end)
  const entries = run.flatMap((column) => column.entries)
  const lead = at.group === undefined ? undefined : entries.find(leads)
  const thread = one ? undefined : lead
  const focus = on ? beside : at.entries[at.active]
  const columnOf = (entry: Entry | undefined) =>
    entry && run.find((column) => column.entries.includes(entry))
  const agent = columnOf(thread)
  // With the Thread at the left, the first column beside its own is the
  // upper tile, with what may be stacked with the Thread, and every one
  // after it the lower. A Group of the engine's own making has one column
  // there, its Deck.
  const [deck, ...below] = thread ? run.filter((one) => one !== agent) : []
  // In focus at the right, it is in front; with the focus on the Thread,
  // the first column of the right shows the one it showed last.
  const first =
    deck ??
    run.find((column) => column.entries.some((entry) => entry !== thread))
  const shows = focus !== thread ? focus : first?.entries[first.active]
  const lower = below.flatMap((column) => column.entries)
  const upper = [
    ...entries.filter((entry) => entry !== thread && !lower.includes(entry)),
    ...(beside ? [beside] : []),
  ]
  // The one in focus, else the one its first column shows.
  const tileOf = (panes: Entry[], column: Column | undefined): CardTile => {
    const inFocus = panes.indexOf(focus as Entry)
    const shown = panes.indexOf(column?.entries[column.active] as Entry)
    return { panes, front: Math.max(0, inFocus < 0 ? shown : inFocus) }
  }
  // Of the lower tile's columns, the one the focus was in last, where the
  // old window left it more than one (#3879); the first once the trail,
  // which holds a workspace's last 16 Panes, has it no more.
  const last = workspace.trail?.findLast((id) =>
    lower.some((entry) => entry.id === id)
  )
  const lowest =
    below.find((column) => column.entries.some(({ id }) => id === last)) ??
    below[0]
  const tiles = [
    ...(upper.length > 0 ? [tileOf(upper, first)] : []),
    ...(lower.length > 0 ? [tileOf(lower, lowest)] : []),
  ]
  const panes = [...upper, ...lower]
  const front = Math.max(0, panes.indexOf(shows as Entry))
  // The Thread beside stands in a Group of its own: in front, the panel
  // is the Group's own first column on the right, as wide.
  const panel = columnOf(panes[front]) ?? (beside && first)
  const two = agent !== undefined && panel !== undefined && agent !== panel
  // The panel's two tiles are one side: whichever has the focus.
  const whole = run.some(
    (column) => column.whole && (column === agent) === (at === agent)
  )
  return {
    thread,
    lead,
    panes,
    tiles,
    ...(beside && { beside }),
    front,
    focus: focus?.id,
    ...(two && {
      ...(whole && { whole: focus === thread ? "agent" : "panel" }),
      columns: {
        thread: agent.id,
        ...(lower.length > 0 && deck && { upper: deck.id }),
      },
      // The Agent's column alone is as wide as it says: one that holds
      // the two sides says how wide the two are.
      ...(agent.width !== undefined && { width: share(agent.width) }),
      ...(lower.length > 0 &&
        deck?.height !== undefined && { height: share(deck.height) }),
    }),
  }
}

/** What the card draws from: the workspace with its focus on the Group
 * it shows, the Thread beside that Group, and whether the focus is on it. */
export type Shown = { workspace: Workspace; beside?: Entry; on?: boolean }

/**
 * The Group the card shows and the Thread beside it (row 96; #3426):
 * the Group the focus is in, or, with the focus on a Thread beside
 * another's, that one's Group, the Thread beside in front. The pairs are
 * this device's (`Workspaces.beside`), as the model's `look` kept them.
 * `leads` says which Pane leads a Group.
 */
export function besideIn(
  workspaces: Workspaces,
  leads: (entry: Entry) => boolean
): Shown {
  const workspace = current(workspaces)
  const pairs = workspaces.beside ?? []
  const now = focused(workspaces)
  const hosted = pairs.find((pair) => pair.thread === now?.id)
  const spot = hosted && find(workspaces, hosted.host)
  if (now && spot) {
    const host = workspaces.list[spot.workspace]
    return { workspace: { ...host, focus: spot.column }, beside: now, on: true }
  }
  const lead = hostOf(workspace, leads)
  const pair = pairs.find((one) => one.host === lead?.id)
  const beside = pair && entries(workspaces).find((e) => e.id === pair.thread)
  return beside ? { workspace, beside } : { workspace }
}

/** The Thread that leads the Group in focus on `workspace`, if it is in
 * one. */
export function hostOf(
  workspace: Workspace,
  leads: (entry: Entry) => boolean
): Entry | undefined {
  const at = workspace.columns[workspace.focus]
  if (at?.group === undefined) return undefined
  const { start, end } = runOf(workspace.columns, workspace.focus)
  const run = workspace.columns.slice(start, end)
  return run.flatMap((column) => column.entries).find(leads)
}

/** A Group as the overview draws it (#2742, row 99): its Thread, the
 * Pane that leads it, if one does; its other Panes; whether the focus is
 * in it. A Pane in no Group stands alone, with no lead. */
export type Group = { lead?: Entry; panes: readonly Entry[]; on: boolean }

/** Every Group of every workspace, in their order, and each Pane in no
 * Group alone; what the new window's overview draws (`next/Overview`). */
export function groupsOf(
  state: Workspaces,
  leads: (entry: Entry) => boolean
): Group[] {
  const now = focused(state)?.id
  const groups: Group[] = []
  for (const { columns } of state.list) {
    for (let c = 0; c < columns.length;) {
      const column = columns[c]
      if (column.group === undefined) {
        for (const entry of column.entries)
          groups.push({ panes: [entry], on: entry.id === now })
        c++
        continue
      }
      const { end } = runOf(columns, c)
      const all = columns.slice(c, end).flatMap((one) => one.entries)
      // Each Thread is a Task of its own, one beside another's too (row
      // 96): the first leads the Group's Panes, the others stand alone.
      const [lead, ...others] = all.filter(leads)
      const panes = all.filter((entry) => !leads(entry))
      groups.push({
        ...(lead && { lead }),
        panes,
        on: [lead, ...panes].some((entry) => entry?.id === now),
      })
      for (const thread of others)
        groups.push({ lead: thread, panes: [], on: thread.id === now })
      c = end
    }
  }
  return groups
}

/** The Group whose lead is `lead`: in the new window, its Agent's Pane
 * in a window of its own takes it there, the Task's card (#4263). */
export function groupLed(
  state: Workspaces,
  lead: string,
  leads: (entry: Entry) => boolean
): Group | undefined {
  return groupsOf(state, leads).find((group) => group.lead?.id === lead)
}

/** The Panes `away` in windows of their own (ADR 0025, decision 9), with
 * every Pane of a Group whose lead is: the Task's window draws them, and
 * a Pane draws in one window only (#4263). `away` itself where none is. */
export function awayWith(
  state: Workspaces,
  away: ReadonlySet<string>,
  leads: (entry: Entry) => boolean
): ReadonlySet<string> {
  if (away.size === 0) return away
  const more = groupsOf(state, leads)
    .filter(({ lead }) => lead !== undefined && away.has(lead.id))
    .flatMap(({ panes }) => panes.map((pane) => pane.id))
  return more.length === 0 ? away : new Set([...away, ...more])
}

/** `state` as the card shows it: with the focus on a Thread beside
 * another's, the focus on that one, the Group the card draws; else
 * `state`. What acts on the Group in focus, as a reopen, reads this. */
export function shownFrom(state: Workspaces): Workspaces {
  const now = focused(state)?.id
  const pair = state.beside?.find((one) => one.thread === now)
  if (!pair || !find(state, pair.host)) return state
  return focusEntry(state, pair.host)
}

/**
 * What the Group in focus closed last, while one call brings it back
 * (`workspaces.reopen`; #2742, row 56): none while it kept nothing, and
 * none while a Pane that is the same one by its kind (`identity`, the
 * registry's) stands on any workspace. The engine knows a Pane by all
 * its args, and would open a second beside the one the window takes for
 * it.
 */
export function closedIn(
  workspaces: Workspaces,
  identity: Identity
): Closed | undefined {
  const { workspace, column } = focusedColumn(workspaces)
  const kept = workspace.closed?.find((one) => one.group === column?.group)
  if (!kept) return undefined
  const was = { project: kept.project, pane: paneOf(kept) }
  const stands = entries(workspaces).some((entry) =>
    samePane(entry, was, identity)
  )
  return stands ? undefined : kept
}

/** The Pane a Group closed, as the engine kept it. */
export function paneOf({ kind, args }: Closed): PaneState {
  return { kind, args: args as Args }
}

/**
 * The focus one step on in the card: left and right between the Agent
 * and the tab in front beside it, up and down through the panel's tabs in
 * their order, the upper tile's and then the lower's. With room for
 * `one` side the Agent is a tab too, the first, and every arrow goes
 * along the one row. It stops at the ends, and never leaves the Group for
 * another's.
 */
export function cardStep(
  state: Workspaces,
  leads: (entry: Entry) => boolean,
  direction: Direction,
  one = false
): Workspaces {
  const { workspace, ...beside } = besideIn(state, leads)
  const card = cardOf(workspace, leads, one, beside)
  if (!card) return state
  const { thread, panes, front, focus } = card
  const at = panes.findIndex((pane) => pane.id === focus)
  const before = panes[at - 1]
  const after = at < 0 ? undefined : panes[at + 1]
  const to = {
    left: one ? before : thread,
    right: one ? after : at < 0 ? panes[front] : undefined,
    up: before,
    down: after,
  }[direction]
  return to && to.id !== focus ? focusEntry(state, to.id) : state
}

/** Where a tab of the panel is put: before the `at`th of the others in
 * tile `tile`, past the last the last; or `below`, the first of a new
 * lower tile. */
export type TabSpot = { tile: number; at: number } | "below"

/**
 * The move that puts the panel's tab `entry` at `spot` (rows 39 to 41):
 * one of the engine's own, into the column its new neighbour stands in,
 * or beside its own column as a new lower one, the focus with it. None
 * where it stands there already; below, where the panel is split, or the
 * tab leaves no other in its column, or stands stacked with the Thread;
 * and for a Thread beside, whose place is this device's view and always
 * the last. Never into the Thread's own column: past a tab stacked there
 * it goes to the panel's nearest.
 */
export function tabMoved(
  state: Workspaces,
  leads: (entry: Entry) => boolean,
  entry: string,
  spot: TabSpot
): Plan | undefined {
  const { workspace, ...shown } = besideIn(state, leads)
  const card = cardOf(workspace, leads, false, shown)
  const stays = (one: Entry) => one.id !== entry && one !== shown.beside
  if (!card?.thread || !card.panes.some((one) => one.id === entry))
    return undefined
  if (entry === shown.beside?.id) return undefined
  const to = (place: Place): Plan => ({
    command: { method: "workspaces.move_pane", params: { pane: entry, place } },
    want: entry,
  })
  const columnOf = (id: string) =>
    workspace.columns.find((one) => one.entries.some((each) => each.id === id))
  const agent = columnOf(card.thread.id)
  if (spot === "below") {
    const column = columnOf(entry)
    const last = column?.entries.findLast(stays)
    if (!last || card.tiles.length > 1 || column === agent) return undefined
    return to({ to: "beside", pane: last.id, side: "right" })
  }
  const tile = card.tiles[spot.tile]
  const others = tile?.panes.filter(stays) ?? []
  const at = Math.min(spot.at, others.length)
  const was = tile?.panes.findIndex((one) => one.id === entry)
  if (was === at) return undefined
  const inPanel = (one: Entry) => columnOf(one.id) !== agent
  const before = others.slice(0, at).findLast(inPanel)
  const beside = before ?? others.find(inPanel)
  const column = beside && columnOf(beside.id)
  if (!column) return undefined
  const index =
    column.entries.filter((one) => one.id !== entry).indexOf(beside) +
    (before ? 1 : 0)
  return to({ to: "stack", column: column.id, index })
}

/**
 * Gives the focused column its Group's card whole, or takes it back (ADR
 * 0188): the view's alone, kept while the focus stays there (`look`). A
 * side is the Group's first column, or those after it, the panel's tiles.
 * Where the card draws no two `sides` (#3315), it is only given back.
 */
export function sideWhole(state: Workspaces, sides = true): Workspaces {
  const { workspace, c, column } = focusedColumn(state)
  const { start, end } = runOf(workspace.columns, c)
  if (column?.group === undefined || end - start < 2) return state
  const here = (at: number) => (c === start ? at === c : at > start && at < end)
  const given = workspace.columns.some((one, at) => here(at) && one.whole)
  if (!given && !sides) return state
  const columns = workspace.columns.map<Column>((one, at) =>
    here(at) ? { ...one, whole: given || at !== c ? undefined : true } : one
  )
  const list = state.list.with(state.current, { ...workspace, columns })
  return { ...state, list }
}

/**
 * The move that puts the Thread's column first in the Group the card
 * shows, where the old window let a Pane stand before it (#3879): the
 * view's two sides are the Group's first column and the rest (`whole_in`
 * of `platform/tiling/src/view.rs`), so a side is given the card only once
 * they are the card's own. None where it is first, no Thread leads, or
 * the focus is on a Thread beside, whose own Group the card does not show.
 */
export function threadFirst(
  state: Workspaces,
  leads: (entry: Entry) => boolean
): Plan | undefined {
  const { workspace, on } = besideIn(state, leads)
  const lead = hostOf(workspace, leads)
  if (!lead || on) return undefined
  const { start } = runOf(workspace.columns, workspace.focus)
  const at = workspace.columns.findIndex((one) => one.entries.includes(lead))
  if (at === start) return undefined
  return {
    command: {
      method: "workspaces.move_column",
      params: {
        column: workspace.columns[at].id,
        workspace: workspace.id,
        index: start,
      },
    },
  }
}

/** What keeps the Agent's `column` a `width` of the card, as the Person
 * sized it (`workspaces.size`); with none, the look's own. */
export function sized(column: string, width?: Width): Plan {
  return {
    command: {
      method: "workspaces.size",
      params: { column, ...(width !== undefined && { width }) },
    },
  }
}

/** What keeps the split panel's upper tile, its `column`, a `height` of
 * the panel, as the Person sized it; with none, half. */
export function tiled(column: string, height?: Width): Plan {
  return {
    command: {
      method: "workspaces.tile_height",
      params: { column, ...(height !== undefined && { height }) },
    },
  }
}

/** Where a border of the card stands as it is drawn (`tiles.ts`'s
 * `cardRoom` and `tileRoom`): the share the first side has, the Agent's
 * column or the upper tile, the least and the most it can have, how many
 * pixels the whole is, and how far from the card's edge it starts. */
export type CardRoom = {
  share: number
  least: number
  most: number
  scale: number
  start?: number
}

/** The look's set shares, `steps`, the room has, between its two sides'
 * leasts. */
export const setWidths = (
  { least, most }: CardRoom,
  steps: readonly Width[]
): Width[] => fitting(steps, least, most)

/** The share a border dragged `by` pixels gives, from where the card drew
 * it: held at one of the `steps` when near one. */
export function pulledBy(
  { share, least, most, scale }: CardRoom,
  by: number,
  steps: readonly Width[],
  snap: number
): Width {
  const held = { steps, snap: magnetOf(snap), scale }
  return widthFor(share + by / scale, held, least, most)
}

/** The set share one on, or back, of those the room has, from the one
 * `kept`, else the one drawn: what is kept goes before what is drawn, as
 * a second press may come before the first one's drawing. Within a pixel
 * of a set share, it is at it, however it got there. */
function stepped(
  room: CardRoom,
  steps: readonly Width[],
  kept: number | undefined,
  by: 1 | -1,
  wrap: boolean
): Width | undefined {
  const now = Math.min(room.most, Math.max(room.least, kept ?? room.share))
  const fit = setWidths(room, steps)
  const at = fit
    .map((step) => share(step) ?? 0)
    .find((step) => Math.abs(step - now) * room.scale < 1)
  return nextStep(fit, at ?? now, by, wrap)
}

/**
 * The Agent's column one set width on, or back, round (#2742, row 53):
 * of the look's, only those the card has room for. From a width
 * between two, the next past it. None where the card shows no Thread
 * beside a panel, as with one side whole: the Person would not see it.
 */
export function agentStep(
  state: Workspaces,
  leads: (entry: Entry) => boolean,
  room: CardRoom | undefined,
  look: Pick<Columns, "presets">,
  by: 1 | -1,
  wrap: boolean
): Plan | undefined {
  const { workspace, ...beside } = besideIn(state, leads)
  const shown = cardOf(workspace, leads, false, beside)
  if (!room || !shown?.columns || shown.whole) return undefined
  const next = stepped(room, look.presets, shown.width, by, wrap)
  return next === undefined ? undefined : sized(shown.columns.thread, next)
}

/**
 * The split panel's tile in focus one set height taller, or shorter
 * (#4201): of the look's `heights`, those the panel has room for, round
 * where `wrap` says. The lower tile taller is the upper one shorter.
 * None where the panel is not in two tiles, or the focus is in neither.
 */
export function tileStep(
  state: Workspaces,
  leads: (entry: Entry) => boolean,
  room: CardRoom | undefined,
  look: Pick<Columns, "heights">,
  by: 1 | -1,
  wrap = false
): Plan | undefined {
  const { workspace, ...beside } = besideIn(state, leads)
  const shown = cardOf(workspace, leads, false, beside)
  const upper = shown?.columns?.upper
  if (!room || !shown || upper === undefined) return undefined
  const [top, bottom] = shown.tiles
  const inTile = (tile: CardTile | undefined) =>
    tile?.panes.some((pane) => pane.id === shown.focus) === true
  const toward = inTile(top) ? by : inTile(bottom) ? (-by as 1 | -1) : undefined
  if (toward === undefined) return undefined
  const next = stepped(room, look.heights, shown.height, toward, wrap)
  return next === undefined ? undefined : tiled(upper, next)
}
