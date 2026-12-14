/**
 * A Thread beside another's (row 96; #3426): in the new window "Open
 * beside" puts a Task as the last tab of the card in front, not as a
 * column of its own. The pairs are this device's view
 * (`Workspaces.beside`, `View.beside`), and the rule that keeps them,
 * one Thread in one place and gone with either Pane, is the model's
 * `look` (`platform/tiling/src/view.rs`). Here: how a pair is put and
 * taken out, and which Group the card shows by them.
 */
import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import type { Step } from "./arrange"
import type { Shown } from "./card"
import {
  current,
  entries,
  type Entry,
  find,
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
  if (!host || !step) return step
  if ("command" in step) return { ...step, beside: host.id }
  const now = focused(step)
  return now && now.id !== host.id ? putBeside(step, host.id, now.id) : step
}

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

/** `state` with the Thread `thread` put beside `host`'s, last: what the
 * model's `look` keeps of it, it says (one Thread, one place). */
export function putBeside(
  state: Workspaces,
  host: string,
  thread: string
): Workspaces {
  return { ...state, beside: [...(state.beside ?? []), { host, thread }] }
}

/** `state` with the Thread `thread` beside no other's. */
export function dropBeside(state: Workspaces, thread: string): Workspaces {
  const beside = (state.beside ?? []).filter((one) => one.thread !== thread)
  return beside.length === state.beside?.length ? state : { ...state, beside }
}
