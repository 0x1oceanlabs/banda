/** An entry as a line of its own (ADR 0091, decision 2). */
import { Entry } from "../entries"
import { folds, holds } from "../thread/findIn"
import type { LineProps } from "./types"

export function EntryLine({ line, facts }: LineProps<"item">) {
  const entry = facts.of(line.item)
  // Messages already participate in Find, even for a single character.
  const exchange = entry.writer || line.item.body.kind === "sent"
  return (
    <Entry
      item={line.item}
      {...entry}
      found={
        exchange ? holds(line, facts.finding) : folds(line.item, facts.finding)
      }
    />
  )
}
