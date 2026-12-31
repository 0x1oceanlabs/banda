/** One Question, followed in the Task that asked it, from elsewhere. */
import { useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"

/** What of its Task changes it, or what is said of it. */
const CHANGES = [
  "question.answered",
  "question.closed",
  "thread.renamed",
  "thread.deleted",
]

/** Its Task's page with it alone, read again as it changes, or with
 * another `round`. */
export function useQuestion(
  engine: Engine,
  { project, task, item }: { project: ProjectId; task: string; item: string },
  round?: number
) {
  const source = useMemo(
    () => ({
      read: () =>
        engine.call("agents.task", { thread: task, entry: item }, { project }),
      filter: { module: "agents", subject: task, kinds: CHANGES },
      apply: () => READ_AGAIN,
    }),
    [engine, project, task, item]
  )
  return useLive(engine, project, source, round)
}
