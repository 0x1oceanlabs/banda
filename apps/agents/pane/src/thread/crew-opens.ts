import { useEffect } from "react"
import type { Crew, ThreadId } from "@banda/contract/agents"
import type { PaneProps } from "@banda/ui/pane"
import { toOpen } from "./crew-pane"
import { crewOpening, OPEN_CREW, openedCrews, rememberOpened } from "./CrewPane"

/**
 * A Thread's Crew Pane opens by itself, once a Crew, where it opens
 * `beside` it, and leaves the focus be; closed, it stays closed for that
 * Crew (ADR 0103, decision 22). Over a Thread alone it does not: a screen
 * would cover what the Person writes. `writer` is the Agent whose Thread
 * this is, in whose Group it opens.
 */
export function useCrewOpens(
  run: PaneProps<unknown>["run"],
  { project, thread }: { project: string; thread: ThreadId | null },
  crews: readonly Crew[] | undefined,
  beside: boolean,
  writer: string | undefined
) {
  useEffect(() => {
    if (!run || thread === null || !beside || !crews) return
    const opening = toOpen(crews, openedCrews())
    if (opening.length === 0) return
    rememberOpened(opening.map((crew) => crew.id))
    const quiet = { agent: writer, quiet: true }
    for (const crew of opening)
      run(OPEN_CREW, crewOpening(project, thread, crew.id, quiet))
  }, [crews, run, thread, beside, project, writer])
}
