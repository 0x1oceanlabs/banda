/**
 * What the new window's one card shows (#2742, rows 35 and 37; ADR 0188):
 * the Group the focus is in, as the engine arranged it (ADR 0065, ADR
 * 0134). Its Thread stands at the left, the Agent's column; every other
 * Pane of the Group is a tab at the right, one in front. A pure reader of
 * the Tiling's workspace: it places nothing, and keeps nothing. The card
 * draws by it (`next/Card.tsx`).
 */
import type { Closed } from "@banda/contract/workspaces"
import type { Args } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import { logged, type Plan } from "./arrange"
import type { Entry, Identity, Workspace, Workspaces } from "./model"
import { entries, focusedColumn, free, runOf, samePane, share } from "./model"

type InCard = {
  /** The Group's Thread, its Agent's column: the Pane that leads it.
   * None for a Pane in no Group, which stands alone, and where the card
   * has room for one side only: there it is the first tab. */
  thread?: Entry
  /** The Group's Thread wherever it stands, at the left or as the first
   * tab: its Agent's head, which has no close, as a Task has none. */
  lead?: Entry
  /** The other Panes, in the columns' order: the card's tabs. */
  panes: readonly Entry[]
  /** Which of `panes` is in front: the one in focus, else the one its
   * column shows. */
  front: number
  /** The Pane that has the focus. */
  focus: string | undefined
  /** The side that has the card whole, where it has two: the column the
   * focus is in is `full`, the engine's fact (`workspaces.maximize`, the
   * old window's Mod+F). `agent`: the Person hid the side panel, and a
   * Pane an Agent opens since stays behind it (#2742, row 38); `panel`:
   * it has the whole card. */
  whole?: "agent" | "panel"
  /** The two sides' columns, the ones the buttons ask for whole: the
   * Thread's, and the one of the Pane in front. None where the two share
   * a column, as the Person may have stacked them in the old window:
   * one column's fact cannot say which side has the card. */
  columns?: { thread: string; panel: string }
  /** The columns `full` still that the card shows as no side whole: a
   * side is whole only while the focus stays in it, and an Agent alone
   * has no side to hide. The card asks the engine to take each back
   * (`sided`), so going back finds the two beside each other, and a Pane
   * that comes beside an Agent is not hidden by a width nobody saw. */
  left: readonly string[]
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
 * tab, the Thread first.
 */
export function cardOf(
  workspace: Workspace,
  leads: (entry: Entry) => boolean,
  one = false
): InCard | undefined {
  const { columns } = workspace
  const at = columns[workspace.focus]
  if (at === undefined) return undefined
  const { start, end } = runOf(columns, workspace.focus)
  const run = columns.slice(start, end)
  const entries = run.flatMap((column) => column.entries)
  const lead = at.group === undefined ? undefined : entries.find(leads)
  const thread = one ? undefined : lead
  const panes = entries.filter((entry) => entry !== thread)
  const focus = at.entries[at.active]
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
  const panel = columnOf(panes[front])
  const two = agent !== undefined && panel !== undefined && agent !== panel
  return {
    thread,
    lead,
    panes,
    front,
    focus: focus?.id,
    ...(two && {
      ...(at.full && { whole: focus === thread ? "agent" : "panel" }),
      columns: { thread: agent.id, panel: panel.id },
      // The Agent's column alone is as wide as it says: one that holds
      // the two sides says how wide the two are.
      ...(agent.width !== undefined && { width: share(agent.width) }),
    }),
    // With no Agent's column, as with room for one side only, a column's
    // width is the old window's to read: the card leaves it as it is.
    left: agent
      ? run
          .filter((column) => column.full && !(two && column === at))
          .map((column) => column.id)
      : [],
  }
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
 * What gives a side the card whole, or takes it back: its `column` the
 * whole screen wide, the one call the key ends in too (`column.maximize`,
 * `resized`). The side asked for has the focus first, so it is the one
 * the card reads.
 */
export function sided(column: string, full: boolean): Plan {
  return {
    command: { method: "workspaces.maximize", params: { column, full } },
  }
}

/** What keeps the Agent's `column` a `share` of the card wide, as the
 * Person dragged it (`workspaces.size`); with none, the look's own. */
export function sized(column: string, share?: number): Plan {
  return {
    command: {
      method: "workspaces.size",
      params: { column, ...(share !== undefined && { width: free(share) }) },
    },
  }
}

/**
 * What takes back a column the card shows as no side whole (`left`),
 * asked by the card itself and not by a gesture. One the engine refuses
 * is logged as ever, and `stop` hears of it, so the card asks for that
 * column no more: it never asks in a loop (#3254).
 */
export function givenBack(column: string, stop: () => void): Plan {
  return {
    ...sided(column, false),
    refused: (error) => {
      logged(error)
      stop()
    },
  }
}
