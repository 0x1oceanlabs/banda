/** A Task's title on the Usage page (ADR 0216), by its ID, read on its
 * machine: also an archived one's. */
import { useLive } from "@banda/ui/hooks/use-live"
import type { Filler, UsageTaskProps } from "@banda/ui/slots"
import { useMemo } from "react"
import { titleSource } from "../entries/parts/NoticeTask"

function UsageTask({ engine, project, task }: UsageTaskProps) {
  const source = useMemo(
    () => titleSource(engine, project, task),
    [engine, project, task]
  )
  const named = useLive(engine, project, source)
  if (named.state === "loading") return <span aria-hidden>…</span>
  const title = named.state === "ready" ? named.view.title : undefined
  return title === undefined ? (
    <span className="text-muted-foreground">A Task that is gone</span>
  ) : (
    <span title={title}>{title || "New Task"}</span>
  )
}

export const usageTask: Filler<"usage.task"> = {
  id: "agents.usage-task",
  slot: "usage.task",
  Fill: UsageTask,
}
