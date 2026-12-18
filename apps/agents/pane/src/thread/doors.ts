/**
 * A Thread's doors to another Task its chat names (#4264; #2742, the
 * second-agent mock): one whose Agent wrote here, one of another Project,
 * and one this Thread's Agent asked or told. In the new window a Task a
 * chat names is a Task of its own: its own card, with the way back in
 * its head (`pane.follow`); one the Agent asked is of its work, a tab of
 * its card (`pane.beside`). The old window opens each beside, or there.
 */
import type { ProjectId } from "@banda/contract"
import type { FromTask } from "@banda/contract/agents"
import type { Run } from "@banda/core/react"
import { paneOf, type PaneProps } from "@banda/ui/pane"
import { threadPaneOf } from "../list/rows"
import { threadPane } from "../ThreadPane"
import type { ThreadActs } from "./context"

export function taskDoors(
  project: ProjectId,
  next: boolean,
  run: Run | undefined,
  open: PaneProps<unknown>["open"]
): Pick<ThreadActs, "openThread" | "openAsked" | "openFrom"> {
  const by = (action: string) => (other: Parameters<typeof threadPaneOf>[0]) =>
    next && run
      ? run(action, { project, pane: threadPaneOf(other) })
      : open(threadPaneOf(other), "right")
  return {
    openThread: by("pane.follow"),
    openAsked: by("pane.beside"),
    // Where the Window puts a Pane picked of its Project, as a toast's
    // click does. Its Harness the Task says itself, once it is read there.
    openFrom: ({ project: to, thread: id, title }: FromTask) =>
      run?.(next ? "pane.follow" : "pane.pick", {
        project: to,
        pane: paneOf(threadPane, { thread: id, harness: "", title }),
      }),
  }
}
