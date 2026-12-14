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
import { type Entry, focusEntry, focused, type Workspaces } from "./model"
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
