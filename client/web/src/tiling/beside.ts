/**
 * A Thread beside another's (row 96; #3426): in the new window "Open
 * beside" puts a Task as the last tab of the card in front, not as a
 * column of its own. The pairs are this device's view
 * (`Workspaces.beside`, `View.beside`), and the rule that keeps them,
 * one Thread in one place and gone with either Pane, is the model's
 * `look` (`platform/tiling/src/view.rs`). Here: how a pair is put and
 * taken out; which Group the card shows by them is the card's
 * (`besideIn` of `card.ts`).
 */
import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import type { Step } from "./arrange"
import { besideIn, hostOf } from "./card"
import {
  current,
  type Entry,
  find,
  focusEntry,
  focused,
  runOf,
  type Workspace,
  type Workspaces,
} from "./model"
import { picking, type Placing } from "./opening"

/**
 * Puts the Task picked beside the Thread the card shows (`pane.beside`
 * in the new window; row 96, #3426): goes to its Thread as `picking`
 * does, and once it stands, it is a tab of that one's card. The pair is
 * this device's view; the model's `look` keeps one Thread in one place.
 * With no Thread in the card, it only goes there.
 */
export function besiding(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  placing: Placing,
  leads: (entry: Entry) => boolean
): Step {
  const shown = besideIn(workspaces, leads)
  const host = hostOf(shown.workspace, leads)
  const step = picking(workspaces, project, pane, placing)
  // Only a Task's Thread stands beside another's: a Pane of a Group, or
  // an Item's, is only gone to.
  if (!host || !step || !leads({ id: "", project, pane })) return step
  if ("command" in step) return { ...step, beside: host.id }
  const now = focused(step)
  if (!now || now.id === host.id) return step
  // The model's steps build the workspaces anew: the pairs are these.
  const kept = { ...step, beside: step.beside ?? workspaces.beside }
  return putBeside(kept, host.id, now.id)
}

/** `state` with the Thread `thread` put beside `host`'s, last: what the
 * model's `look` keeps of it, it says (one Thread, one place). */
export function putBeside(
  state: Workspaces,
  host: string,
  thread: string
): Workspaces {
  return { ...state, beside: [...(state.beside ?? []), { host, thread }] }
}

/** `state` with the Thread `thread` beside no other's: the focus on it
 * goes back to the one it stood beside, whose card stays. */
export function dropBeside(state: Workspaces, thread: string): Workspaces {
  const pair = state.beside?.find((one) => one.thread === thread)
  if (!pair) return state
  const beside = state.beside!.filter((one) => one !== pair)
  const left = { ...state, beside }
  if (focused(state)?.id !== thread) return left
  return { ...focusEntry(left, pair.host), beside }
}

/** Whether `entry` is in sight to take the focus: on the workspace on
 * screen, or in the card a Thread beside another's shows, its own tab
 * or its host's Group, which stand on another workspace. */
export function inSight(state: Workspaces, entry: string): boolean {
  const on = (workspace?: Workspace) =>
    !!workspace?.columns.some((c) => c.entries.some((e) => e.id === entry))
  if (on(current(state))) return true
  // A Thread beside, while the card it is a tab of shows.
  const pairs = state.beside ?? []
  const shown = shownFrom(state)
  const workspace = current(shown)
  const { start, end } = runOf(workspace.columns, workspace.focus)
  const group = workspace.columns.slice(start, end).flatMap((c) => c.entries)
  if (
    pairs.some((p) => p.thread === entry && group.some((e) => e.id === p.host))
  )
    return true
  // Its host's Group, while the Thread beside is in front.
  return shown !== state && on(workspace)
}

/** `state` as the card shows it: with the focus on a Thread beside
 * another's, the focus on that one, the Group the card draws; else
 * `state`. What acts on the Group in focus, as a reopen, reads this. */
export function shownFrom(state: Workspaces): Workspaces {
  const now = focused(state)?.id
  const pair = state.beside?.find((one) => one.thread === now)
  if (!pair || !find(state, pair.host)) return state
  return { ...focusEntry(state, pair.host), beside: state.beside }
}
