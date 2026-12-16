/**
 * What the new window's one card shows (#2742, rows 35 and 37; ADR 0188):
 * the Group the focus is in, as the engine arranged it (ADR 0065, ADR
 * 0134). Its Thread stands at the left, the Agent's column; every other
 * Pane of the Group is a tab at the right, one in front, and the Thread
 * this device put beside it, last (row 96; `besideIn`). A pure reader of
 * the Tiling's workspace: it places nothing, and keeps nothing. The card
 * draws by it (`next/Card.tsx`).
 */
import type { Columns } from "@banda/contract/look"
import type { Closed } from "@banda/contract/workspaces"
import { magnetOf } from "@banda/ui/lib/borders"
import type { Args } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import type { Plan } from "./arrange"
import type { Entry, Identity, Workspace, Workspaces } from "./model"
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

type InCard = {
  /** The Group's Thread, its Agent's column: the Pane that leads it.
   * None for a Pane in no Group, which stands alone, and where the card
   * has room for one side only: there it is the first tab. */
  thread?: Entry
  /** The Group's Thread wherever it stands, at the left or as the first
   * tab: its Agent's head, which has no close, as a Task has none. */
  lead?: Entry
  /** The other Panes, in the columns' order, then the Thread beside: the
   * card's tabs. */
  panes: readonly Entry[]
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
   * width of the Agent's alone. */
  columns?: { thread: string }
  /** The share of the card the Agent's column has, as the Person sized
   * the Thread's column (`workspaces.size`); none for the look's own, as
   * where the two sides are not two columns. */
  width?: number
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
  const panes = [
    ...entries.filter((entry) => entry !== thread),
    ...(beside ? [beside] : []),
  ]
  const focus = on ? beside : at.entries[at.active]
  // In focus at the right, it is in front; with the focus on the Thread,
  // the first column of the right shows the one it showed last. A Group
  // of the engine's own making has one column there, its Deck.
  const first = run.find((column) =>
    column.entries.some((entry) => entry !== thread)
  )
  const shows = focus !== thread ? focus : first?.entries[first.active]
  const front = Math.max(0, panes.indexOf(shows as Entry))
  const columnOf = (entry: Entry | undefined) =>
    entry && run.find((column) => column.entries.includes(entry))
  const agent = columnOf(thread)
  // The Thread beside stands in a Group of its own: in front, the panel
  // is the Group's own first column on the right, as wide.
  const panel = columnOf(panes[front]) ?? (beside && first)
  const two = agent !== undefined && panel !== undefined && agent !== panel
  return {
    thread,
    lead,
    panes,
    ...(beside && { beside }),
    front,
    focus: focus?.id,
    ...(two && {
      ...(at.whole && { whole: focus === thread ? "agent" : "panel" }),
      columns: { thread: agent.id },
      // The Agent's column alone is as wide as it says: one that holds
      // the two sides says how wide the two are.
      ...(agent.width !== undefined && { width: share(agent.width) }),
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

/** The card's two sides as they are drawn (`tiles.ts`'s `cardRoom`): the
 * share the Agent's column has, the least and the most it can have, and
 * how many pixels the whole is. */
export type CardRoom = {
  share: number
  least: number
  most: number
  scale: number
}

/** The look's set widths the card has room for, between its two sides'
 * leasts. */
export const setWidths = (
  { least, most }: CardRoom,
  { presets }: Pick<Columns, "presets">
): Width[] => fitting(presets, least, most)

/** The width the Agent's column takes dragged `by` pixels from where the
 * card drew it: held at a set width when near one. */
export function pulledBy(
  { share, least, most, scale }: CardRoom,
  by: number,
  { presets: steps, snap }: Pick<Columns, "presets" | "snap">
): Width {
  const held = { steps, snap: magnetOf(snap), scale }
  return widthFor(share + by / scale, held, least, most)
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
  const { least, most, scale } = room
  // What the column keeps goes before what is drawn: a second press may
  // come before the first one's drawing.
  const now = Math.min(most, Math.max(least, shown.width ?? room.share))
  const fit = setWidths(room, look)
  // Within a pixel of a set width it is at it, however it got there.
  const at = fit
    .map((step) => share(step) ?? 0)
    .find((step) => Math.abs(step - now) * scale < 1)
  const next = nextStep(fit, at ?? now, by, wrap)
  return next === undefined ? undefined : sized(shown.columns.thread, next)
}
