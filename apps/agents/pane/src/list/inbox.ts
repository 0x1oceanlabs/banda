/**
 * A Project's Threads as its machine's inbox says them (`calls.inbox`,
 * P4-5b): its list whole, then each row that changed whole, those gone and
 * the list's other fields, as the engine read them for this Person; and
 * what each Thread at work does. Nothing here works out a row: each is put
 * in its place by its time, as the list puts a row the engine said
 * (`placed`).
 */
import type {
  ListedThread,
  ThreadList,
  ThreadsDoing,
} from "@banda/contract/agents"
import type { InboxPiece } from "@banda/ui/pane"
import {
  type Doings,
  heardDoing,
  NOTHING_DOING,
  placed,
  withLeft,
} from "./list"

/** What the list keeps of a Project from its inbox. */
export type InboxView = { list: ThreadList; doings: Doings }

/** `view` after `piece`: none before the inbox said the list. */
export function takeInbox(
  view: InboxView | undefined,
  piece: InboxPiece
): InboxView | undefined {
  switch (piece.type) {
    case "listed":
      return {
        list: withLeft(piece.list as unknown as ThreadList),
        doings: view?.doings ?? NOTHING_DOING,
      }
    case "moved": {
      if (!view) return undefined
      const gone = new Set(piece.gone)
      let tasks = view.list.tasks.filter((task) => !gone.has(task.id))
      for (const row of (piece.rows ?? []) as unknown as ListedThread[])
        tasks = placed(tasks, row)
      const list: Record<string, unknown> = { ...view.list, tasks }
      for (const [key, value] of Object.entries(piece.head ?? {}))
        if (value === null) delete list[key]
        else list[key] = value
      // Those that left are taken anew only as the engine says them anew:
      // the same ones else, so none is followed again.
      const now = list as unknown as ThreadList
      return {
        ...view,
        list: "went" in (piece.head ?? {}) ? withLeft(now) : now,
      }
    }
    case "doing":
      return (
        view && {
          ...view,
          doings: heardDoing(
            view.doings,
            piece.piece as unknown as ThreadsDoing
          ),
        }
      )
  }
}
