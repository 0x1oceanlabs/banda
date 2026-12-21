/**
 * What opens a Task's side chat (ADR 0209), apart from its Pane
 * (`SidePane.tsx`), which draws the Thread that asks for it.
 */
import type { PaneProps } from "@banda/ui/pane"
import type { ThreadState } from "./state"

/** The action that opens the Task's side chat, by `project` and `item`,
 * and asks it the words `ask`, if any. */
export const OPEN_SIDE = "agents.side.open"

/** What `/side` in the Message box of `thread` does with the words after
 * it: none where nothing runs an action, before the Task is read, and in
 * a side chat, which has none of its own. */
export function sideOpener(
  run: PaneProps<unknown>["run"],
  project: string,
  thread: string | null,
  state: Pick<ThreadState, "sideOf"> | undefined
): ((ask: string, question?: string) => void) | undefined {
  if (!run || !thread || !state || state.sideOf !== undefined) return undefined
  return (ask, question) =>
    run(OPEN_SIDE, {
      project,
      item: thread,
      ...(ask && { ask }),
      ...(question && { question }),
    })
}
