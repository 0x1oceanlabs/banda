/**
 * What the new window's one card shows (#2742, rows 35 and 37; ADR 0188):
 * the Group the focus is in, as the engine arranged it (ADR 0065, ADR
 * 0134). Its Thread stands at the left, the Agent's column; every other
 * Pane of the Group is a tab at the right, one in front. A pure reader of
 * the Tiling's workspace: it places nothing, and keeps nothing. The card
 * draws by it (`next/Card.tsx`).
 */
import type { Plan } from "./arrange"
import type { Entry, Workspace } from "./model"
import { runOf } from "./model"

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
  /** The side that has the card whole, where it has two: the column of
   * the Pane in focus is `full`, the engine's fact (`workspaces.maximize`,
   * the old window's Mod+F). `agent`: the Person hid the side panel, and
   * a Pane an Agent opens since stays behind it (#2742, row 38);
   * `panel`: it has the whole card. A Pane the Person goes to shows,
   * whatever the other side keeps. */
  whole?: "agent" | "panel"
  /** The columns the two sides are maximized by: the Thread's, and the
   * one of the Pane in front. */
  columns: { thread?: string; panel?: string }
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
  const full = agent && panel && (focus === thread ? agent : panel).full
  return {
    thread,
    lead,
    panes,
    front,
    focus: focus?.id,
    ...(full && { whole: focus === thread ? "agent" : "panel" }),
    columns: { thread: agent?.id, panel: panel?.id },
  }
}

/**
 * What gives a side the card whole, or takes it back: its `column` the
 * whole screen wide, the one call the key ends in too (`column.maximize`,
 * `resized`). The Pane to show there takes the focus, so that side is
 * the one the card reads.
 */
export function sided(column: string, full: boolean, want?: Entry): Plan {
  return {
    command: { method: "workspaces.maximize", params: { column, full } },
    ...(want && { want: want.id }),
  }
}
