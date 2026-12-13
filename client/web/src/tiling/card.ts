/**
 * What the new window's one card shows (#2742, rows 35 and 37; ADR 0188):
 * the Group the focus is in, as the engine arranged it (ADR 0065, ADR
 * 0134). Its Thread stands at the left, the Agent's column; every other
 * Pane of the Group is a tab at the right, one in front. A pure reader of
 * the Tiling's workspace: it places nothing, and keeps nothing. The card
 * draws by it (`next/Card.tsx`), and the Window says by it what is in
 * sight there (`sightNow`).
 */
import type { Entry, Workspace } from "./model"
import { runOf } from "./model"

export type InCard = {
  /** The Group's Thread, its Agent's column: the Pane that leads it.
   * None for a Pane in no Group, which stands alone, and where the card
   * has room for one side only: there it is the first tab. */
  thread?: Entry
  /** The other Panes, in the columns' order: the card's tabs. */
  panes: readonly Entry[]
  /** Which of `panes` is in front: the one in focus, else the one its
   * column shows. */
  front: number
  /** The Pane that has the focus. */
  focus: string | undefined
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
  const thread = one || at.group === undefined ? undefined : entries.find(leads)
  const panes = entries.filter((entry) => entry !== thread)
  const focus = at.entries[at.active]
  // In focus at the right, it is in front; with the focus on the Thread,
  // the first column of the right shows the one it showed last. A Group
  // of the engine's own making has one column there, its Deck.
  const first = run.find((column) =>
    column.entries.some((entry) => entry !== thread)
  )
  const shows = focus !== thread ? focus : first?.entries[first.active]
  return {
    ...(thread ? { thread } : {}),
    panes,
    front: Math.max(0, panes.indexOf(shows as Entry)),
    focus: focus?.id,
  }
}

/** How much of each column of `workspace` the card shows, by its id: the
 * Thread's and the front tab's whole, any other nothing. */
export function inCard(
  workspace: Workspace,
  leads: (entry: Entry) => boolean
): ReadonlyMap<string, number> {
  const card = cardOf(workspace, leads)
  const shown = new Set([card?.thread, card?.panes[card.front]])
  return new Map(
    workspace.columns.map((column) => [
      column.id,
      column.entries.some((entry) => shown.has(entry)) ? 1 : 0,
    ])
  )
}
