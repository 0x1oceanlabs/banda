/** An entry as a line of its own (ADR 0091, decision 2). */
import { Entry } from "../entries"
import { folds, holds } from "../thread/findIn"
import type { LineProps } from "./types"

export function EntryLine({ line, facts }: LineProps<"item">) {
  const entry = facts.of(line.item)
  return (
    <Entry
      item={line.item}
      {...entry}
      found={
        entry.writer
          ? holds(line, facts.finding)
          : folds(line.item, facts.finding)
      }
    />
  )
}
