/**
 * The Thread gives Markdown one way to look at a table whole (ADR 0193,
 * decision 2), by its entry and its place among its Markdown's tables.
 */
import { createContext, useContext, useMemo, type ReactNode } from "react"
import type { ProjectId } from "@banda/contract"
import { MarkdownTables } from "@banda/ui/components/markdown-table"
import type { PaneProps } from "@banda/ui/pane"
import type { QuestionBody } from "../thread/asks"
import { type Owner, type Part, partsOf } from "./parts"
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
  children: ReactNode
}) {
  return <LookTables value={look}>{children}</LookTables>
}

/** Bind the tables of one Markdown to its entry in the Thread. */
export function EntryTables({
  thread,
  entry,
  part,
  children,
}: {
  thread: string
  entry?: string
  part?: () => string | undefined
  children: ReactNode
}) {
  const look = useContext(LookTables)
  const show = useMemo(() => {
    if (!look || !entry) return
    return (nth: number, keep?: boolean) => {
      const key = part?.()
      if (part && !key) return
      look({ thread, entry, nth, ...(key && { part: key }) }, keep)
    }
  }, [look, thread, entry, part])
  return show ? (
    <MarkdownTables show={show}>{children}</MarkdownTables>
  ) : (
    children
  )
}

/** The card of a Question may be in the chat, on the composer or in
 * place of a pointer. Its parts all belong to the same entry. */
export const QuestionTables = createContext<{
  thread: string | null
  entry: string
  question: QuestionBody
} | null>(null)

export function PartTables({
  part,
  owner,
  children,
}: {
  part: Part
  owner?: Owner
  children: ReactNode
}) {
  const source = useContext(QuestionTables)
  if (!source?.thread) return children
  // Resolve only the requested table. A long form may draw every
  // preview, including hidden ones, on each keystroke.
  const key = () => {
    for (const piece of partsOf(source.question))
      if (piece.owner === owner && piece.part === part) return piece.key
  }
  return (
    <EntryTables thread={source.thread} entry={source.entry} part={key}>
      {children}
    </EntryTables>
  )
}

/** The host's look at a table, through `agents.table.show`, as an Agent
 * or the CLI would. */
export function tablesThrough(
  run: PaneProps<never>["run"],
  project: ProjectId
): LookTable | null {
  if (!run) return null
  return (table, keep) =>
    run("agents.table.show", {
      ...table,
      project,
      ...(keep ? { keep: true } : { whole: true }),
    })
}
