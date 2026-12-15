/**
 * How a Thread looks at one of its images whole (ADR 0193): its host
 * gives the way, as a Pane runs actions, and an image asks for it.
 */
import { createContext, useContext } from "react"
import type { ProjectId } from "@banda/contract"
import type { PaneProps } from "@banda/ui/pane"
import type { TableArgs } from "../table/TablePane"
import type { ImageArgs } from "./ImagePane"

/** Looks at an image whole, in Quick Look; ↵ there keeps it as a Pane. */
export type LookImage = (image: ImageArgs) => void

const Look = createContext<LookImage | null>(null)

/** The host's way to look at an image, for the Thread inside; without
 * one, an image opens nothing. */
export function ImageLook({
  look,
  children,
}: {
  look: LookImage | null
  children: React.ReactNode
}) {
  return <Look value={look}>{children}</Look>
}

export function useLookImage(): LookImage | null {
  return useContext(Look)
}

/** Looks at a reply's table whole: in Quick Look, or with `keep` as a
 * Pane (ADR 0193, decision 2). */
export type LookTable = (table: TableArgs, keep?: true) => void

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
      ...(keep && { keep }),
    })
}

/** The host's look, as a Pane runs actions: through `agents.image.show`,
 * as an Agent or the CLI would. */
export function lookThrough(
  run: PaneProps<never>["run"],
  project: ProjectId
): LookImage | null {
  if (!run) return null
  return ({ image, name, mime }) =>
    run("agents.image.show", { image, name, mime, project })
}
