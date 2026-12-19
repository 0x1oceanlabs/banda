/** What a line of work and a fold share: one line that says what they did
 * and how much they changed, opening to their list (ADR 0058, decision
 * 4). */
import { useState } from "react"
import { Trace } from "@banda/ui/components/trace"
import { WorkFold } from "../entries/parts/WorkFold"
import { useThreadAround } from "../thread/context"
import type { Did, Line } from "../thread/timeline"
import type { LineFacts } from "./types"
import { key, LineOf } from "./index"

/** A line that folds `lines` under its `title`, open while it holds what
 * the Person looks for. */
export function Folded({
  icon,
  title,
  did,
  found,
  lines,
  facts,
  children,
}: {
  icon: React.ReactNode
  title: React.ReactNode
  did?: Did
  children?: React.ReactNode
  found: boolean
  lines: Line[]
  facts: LineFacts
}) {
  const [open, setOpen] = useState(false)
  return (
    <Trace>
      <WorkFold
        icon={icon}
        title={title}
        did={did}
        open={open || found}
        onOpenChange={setOpen}
      >
        {children ?? <List lines={lines} facts={facts} />}
      </WorkFold>
    </Trace>
  )
}

/** The lines a fold or a line of work opens to, one list: its calls and
 * thoughts close together, what it wrote or asked with room around. */
function List({ lines, facts }: { lines: Line[]; facts: LineFacts }) {
  const { card } = useThreadAround()
  return (
    <div className="flex flex-col gap-2 py-0.5">
      {lines.map((line) => (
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
