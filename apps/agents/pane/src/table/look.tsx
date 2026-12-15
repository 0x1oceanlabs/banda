/**
 * How a Thread looks at a reply's table whole (ADR 0193, decision 2): its
 * host gives the way, as a Pane runs actions, and a table asks for it
 * with its message and its place among the message's tables.
 */
import { createContext, useContext } from "react"
import type { ProjectId } from "@banda/contract"
import type { PaneProps } from "@banda/ui/pane"
import type { TableArgs } from "./TablePane"

/** Looks at a reply's table whole: in Quick Look, or with `keep` as a
 * Pane (ADR 0193, decision 2). */
export type LookTable = (table: TableArgs, keep?: boolean) => void

const LookTables = createContext<LookTable | null>(null)

/** The host's way to look at a reply's tables, for the Thread inside. */
export function TableLook({
  look,
  children,
}: {
  look: LookTable | null
  children: React.ReactNode
}) {
  return <LookTables value={look}>{children}</LookTables>
}

export function useLookTable(): LookTable | null {
  return useContext(LookTables)
}

/** The host's look at a table, through `agents.table.show`, as an Agent
 * or the CLI would. */
export function tablesThrough(
  run: PaneProps<never>["run"],
  project: ProjectId
): LookTable | null {
  if (!run) return null
  return ({ thread, entry, nth }, keep) =>
    run("agents.table.show", {
      thread,
      entry,
      nth,
      project,
      ...(keep ? { keep: true } : { whole: true }),
    })
}
