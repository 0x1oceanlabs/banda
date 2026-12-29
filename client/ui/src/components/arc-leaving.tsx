/**
 * The question's `title`, what becomes of an Arc's work as it goes, and the
 * Arc it is handed on to (ADR 0227, decision 8): the one part of the question
 * at Archive, at Turn back into a Task and at Delete. It opens on "No one", as
 * an Arc given work is woken for it.
 */
import type { ProjectId } from "@banda/contract"
import type { ReactNode } from "react"
import { type Found, type Leaves, leavingWords } from "../lib/arc-leaving"
import { DialogDescription, DialogHeader, DialogTitle } from "./dialog"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "./select"

/** No Arc is picked. */
const NONE = "none"

export function ArcLeaving({
  title,
  leaves,
  others,
  to,
  onPick,
  nameOf,
  children,
}: {
  title: string
  leaves: Leaves
  /** The Arcs it may go to, in their Person's order: those whose machine is
   * reached now are offered, and with none, no pick. */
  others: readonly Found[]
  to: Found | undefined
  onPick: (to: Found | undefined) => void
  nameOf: (project: ProjectId) => string | undefined
  /** What else is said, before it: what a pick changes stands at the pick,
   * and so does the room kept for it. */
  children?: ReactNode
}) {
  const arcs = others.filter(({ listed }) => !listed.away)
  const said = (one: Found | undefined) => leavingWords(leaves, one, nameOf)
  // As it is now: it may have been named since, or its machine gone away.
  const picked =
    to && (arcs.find(({ listed }) => listed.id === to.listed.id) ?? to)
  const says = said(picked)
  // Room for the longest of what it may say, so a pick moves nothing.
  const every = [...[undefined, ...arcs].map(said), says]
  const becomes = (
    <DialogDescription className="grid *:[grid-area:1/1]">
      {[...new Set(every)].map((words) => (
        <span
          key={words}
          className={words === says ? undefined : "invisible"}
          aria-hidden={words !== says}
        >
          {words}
        </span>
      ))}
    </DialogDescription>
  )
  return (
    <>
      <DialogHeader>
        <DialogTitle>{title}</DialogTitle>
        {children ?? becomes}
      </DialogHeader>
      {children && becomes}
      {arcs.length > 0 && (
        <div className="flex items-center justify-between gap-2 text-ui">
          Hand its work to
          <Select
            value={to?.listed.id ?? NONE}
            onValueChange={(id) =>
              onPick(arcs.find(({ listed }) => listed.id === id))
            }
          >
            <SelectTrigger aria-label="Hand its work to" className="min-w-0">
              <SelectValue>
                <span className="truncate">
                  {picked?.listed.title ?? "No one"}
                </span>
              </SelectValue>
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={NONE}>No one</SelectItem>
              {arcs.map(({ listed }) => (
                <SelectItem key={listed.id} value={listed.id}>
                  {listed.title}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      )}
    </>
  )
}
