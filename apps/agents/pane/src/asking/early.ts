/**
 * The Questions a Task's entries point at before the first page its chat
 * holds (#4102): no card is drawn for those, so none says it waits. The
 * engine names them, `agents.pointing`, each read where it is asked, but
 * one an entry the chat holds points at too, whose card says it; the line
 * over the composer counts them before the cards' own reports.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { ItemId, PointerWaits, ThreadId } from "@banda/contract/agents"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import { useCallback, useEffect, useEffectEvent, useState } from "react"
import { waitsFor } from "./asking"
import { rereads, taskOf } from "./away"
import { type Pointed, questionOf } from "./in-view"

const NONE: readonly Pointed[] = []

/** What the line counts of one the engine names, as its card would say
 * it: its Question by its Project, its Task's name and its words. */
export function pointedOf({ entry, project, pointed }: PointerWaits): Pointed {
  const { question } = pointed
  const words = question.body.kind === "question" ? waitsFor(question.body) : ""
  return {
    id: entry,
    question: questionOf(project, question.id),
    who: taskOf(pointed),
    words,
    at: question.at,
  }
}

/** Those Task `thread`'s entries point at before `earlier`, the first
 * entry its chat holds, that wait, the first pointed first, as its engine
 * reads them: as the chat opens, as the window comes to the front, and by
 * the cards' clock while one is counted, so one answered elsewhere leaves
 * the count. A page read earlier keeps them until the next read. None
 * with `on` false, for a chat that holds its whole Task, for another Task
 * than the one read, or from an engine that answers no `pointing`. */
export function usePointedEarly(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId | null,
  on: boolean,
  earlier: ItemId | undefined
): readonly Pointed[] {
  const front = useInFront()
  const of = `${project}/${thread}`
  const [read, setRead] = useState<{ of: string; rows: readonly Pointed[] }>()
  const [round, setRound] = useState(0)
  const again = useCallback(() => setRound((round) => round + 1), [])
  const reads = on && !!thread && earlier !== undefined
  const ask = useEffectEvent(() =>
    engine.call(
      "agents.pointing",
      { thread: thread ?? "", before: earlier },
      { project }
    )
  )
  useEffect(() => {
    if (!reads || !front) return
    let stopped = false
    const keep = (rows: readonly Pointed[]) =>
      !stopped &&
      setRead((was) =>
        was?.of === of && same(was.rows, rows) ? was : { of, rows }
      )
    ask().then(
      (rows) => keep(rows.toReversed().map(pointedOf)),
      () => keep(NONE)
    )
    return () => {
      stopped = true
    }
  }, [reads, front, of, round])
  const rows = reads && read?.of === of ? read.rows : NONE
  const ticks = front && rows.length > 0
  useEffect(() => rereads(again, ticks), [again, ticks])
  return rows
}

/** Whether two reads count the same, each the same way. */
function same(one: readonly Pointed[], other: readonly Pointed[]): boolean {
  return (
    one.length === other.length &&
    one.every((a, at) => {
      const b = other[at]
      return (
        a.id === b?.id &&
        a.question === b.question &&
        a.who === b.who &&
        a.words === b.words &&
        a.at === b.at
      )
    })
  )
}
