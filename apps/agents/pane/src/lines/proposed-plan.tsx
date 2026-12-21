/** The plan a turn in plan mode ended with (ADR 0058). */
import { ProposedPlan } from "../entries/parts/ProposedPlan"
import { EntryTables } from "../table/look"
import { useThreadAround } from "../thread/context"
import type { LineProps } from "./types"

export function ProposedPlanLine({ line }: LineProps<"plan">) {
  const { thread } = useThreadAround()
  return (
    <EntryTables thread={thread} entry={line.item.id}>
      <ProposedPlan text={line.item.body.text} />
    </EntryTables>
  )
}
