/** What a line of work and a fold share: one line that says what they did
 * and how much they changed, opening to their list (ADR 0058, decision
 * 4). */
import { Trace } from "@banda/ui/components/trace"
import { Command } from "../entries/parts/ToolCall"
import {
  Counts,
  Kinds,
  WorkFold,
  type WorkSummary,
} from "../entries/parts/WorkFold"
import { holds } from "../thread/findIn"
import { type Line, workDetails } from "../thread/timeline"
import type { LineFacts, LineProps } from "./types"
import { key, LineOf } from "./index"
import { useOpens } from "./opens"
import { Quiet } from "./quiet"

type FoldProps = LineProps<"work" | "fold">

export function Folded({
  line,
  facts,
  quiet,
  ...summary
}: FoldProps &
  WorkSummary & {
    /** An Arc's, under its words: the grey line's parts, and what it
     * leaves out first in its list. */
    quiet?: readonly React.ReactNode[]
  }) {
  const [row, opens] = useOpens(
    holds(line, facts.finding, facts.lanes),
    quiet !== undefined
  )
  if (quiet)
    return (
      <Quiet ref={row} parts={quiet} {...opens}>
        {summary.did && summary.did !== "live" && (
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
      </Quiet>
    )
  return (
    <Trace ref={row} className="scroll-my-16">
      <WorkFold {...summary} {...opens}>
        <Details line={line} facts={facts} />
      </WorkFold>
    </Trace>
  )
}

/** Build the list only inside the open panel. */
function Details({ line, facts }: FoldProps) {
  const details = workDetails(line)
  if (typeof details === "string") return <Command command={details} />
  return <List lines={details} facts={facts} />
}

/** The lines a fold holds, one under another. */
export function List({ lines, facts }: { lines: Line[]; facts: LineFacts }) {
  return (
    <div className="flex flex-col gap-2 py-0.5">
      {lines.map((line) => (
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
