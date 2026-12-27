/** What a line of work and a fold share: one line that says what they did
 * and how much they changed, opening to their list (ADR 0058, decision
 * 4). */
import { useEffect, useRef, useState } from "react"
import { Trace } from "@banda/ui/components/trace"
import { Command } from "../entries/parts/ToolCall"
import {
  Counts,
  Kinds,
  WorkFold,
  type WorkSummary,
} from "../entries/parts/WorkFold"
import { growIntoView } from "../entries/parts/into-view"
import { holds } from "../thread/findIn"
import { type Line, workDetails } from "../thread/timeline"
import type { LineProps } from "./types"
import { key, LineOf } from "./index"

type FoldProps = LineProps<"work" | "fold">

/** Find reveals a match without changing what the Person opened. A quiet
 * line stands at the end of its words, where all it opens to would be out
 * of sight: it comes into view. */
export function Folded({ line, facts, ...summary }: FoldProps & WorkSummary) {
  const [open, setOpen] = useState(false)
  const { quiet = false } = summary
  const row = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (open && quiet && row.current) return growIntoView(row.current)
  }, [open, quiet])
  return (
    <Trace ref={row} className="scroll-my-16">
      <WorkFold
        {...summary}
        open={open || holds(line, facts.finding)}
        onOpenChange={setOpen}
      >
        {/* What a quiet line leaves out, first in its list. */}
        {quiet && summary.did !== "live" && (
          <p className="flex flex-wrap items-center gap-2 pt-0.5 pb-2 text-meta empty:hidden">
            {summary.did.kinds.length > 0 && (
              <span>
                <Kinds did={summary.did} capital />
              </span>
            )}
            <Counts did={summary.did} />
          </p>
        )}
        <Details line={line} facts={facts} />
      </WorkFold>
    </Trace>
  )
}

/** Build the list only inside the open panel. */
function Details({ line, facts }: FoldProps) {
  const details = workDetails(line)
  if (typeof details === "string") return <Command command={details} />
  return (
    <div className="flex flex-col gap-2 py-0.5">
      {details.map((line) => (
        <div key={key(line)} className={room(line)}>
          <LineOf line={line} facts={facts} />
        </div>
      ))}
    </div>
  )
}

/** The room a line of a list takes around it, beyond the list's own gap.
 * Only floating actions need extra room below a message. */
function room(line: Line): string | undefined {
  if (line.kind !== "item") return "my-2"
  switch (line.item.body.kind) {
    case "tool":
    case "thought":
    case "notice":
      return undefined
    case "message":
      return "mt-2"
    default:
      return "my-2"
  }
}
