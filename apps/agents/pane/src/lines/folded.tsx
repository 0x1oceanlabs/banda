/** What a line of work and a fold share: one line that says what they did
 * and how much they changed, opening to their list (ADR 0058, decision
 * 4). */
import { useState } from "react"
import { Trace } from "@banda/ui/components/trace"
import { Command } from "../entries/parts/ToolCall"
import { WorkFold, type WorkSummary } from "../entries/parts/WorkFold"
import { useThreadAround } from "../thread/context"
import { holds } from "../thread/findIn"
import { type Line, workDetails } from "../thread/timeline"
import type { LineProps } from "./types"
import { key, LineOf } from "./index"

type FoldProps = LineProps<"work" | "fold">

/** Find reveals a match without changing what the Person opened. */
export function Folded({ line, facts, ...summary }: FoldProps & WorkSummary) {
  const [open, setOpen] = useState(false)
  return (
    <Trace>
      <WorkFold
        {...summary}
        open={open || holds(line, facts.finding)}
        onOpenChange={setOpen}
      >
        <Details line={line} facts={facts} />
      </WorkFold>
    </Trace>
  )
}

/** Build the list only inside the open panel. */
function Details({ line, facts }: FoldProps) {
  const { card } = useThreadAround()
  const details = workDetails(line)
  if (typeof details === "string") return <Command command={details} />
  return (
    <div className="flex flex-col gap-2 py-0.5">
      {details.map((line) => (
        <div key={key(line)} className={room(line, card)}>
          <LineOf line={line} facts={facts} />
        </div>
      ))}
    </div>
  )
}

/** The room a line of a list takes around it, beyond the list's own gap.
 * Only floating actions need extra room below a message. */
function room(line: Line, card: boolean): string | undefined {
  if (line.kind !== "item") return "my-2"
  switch (line.item.body.kind) {
    case "tool":
    case "thought":
    case "notice":
      return undefined
    case "message":
      return card ? "mt-2" : "mt-2 mb-4"
    default:
      return "my-2"
  }
}
