/** Where the chat of an Arc whose machine is away stopped: one quiet line
 * between two rules, since when and how many messages wait for it (#3889;
 * #2742, row 67). It is gone as the machine answers again. The pill over
 * the Pane says the machine's own state and has the way to try it again;
 * the line says it tells what waits (`useSayWaiting`), so the pill counts
 * it only where another Task's waits too (#3911). */
import type { ProjectId } from "@banda/contract"
import { useMachineOf, useSayWaiting, useWaiting } from "@banda/core/react"
import { useMinute } from "@banda/ui/hooks/use-now"
import { awayWords } from "./arc-words"

const RULE = "h-px flex-1 bg-border"

/** Since when a machine `shown` so is away: when this window last heard
 * it, none where it never did. Stopped, it is as far, and the pill says
 * which. None while it is neither, nor for one that does not let this
 * window in, which the pill says. */
export function awayOf(
  shown: MachineShown
): { since: number | undefined } | undefined {
  const state = shown?.state
  return state?.state === "stopped" ||
    (state?.state === "away" && state.notLetIn === undefined)
    ? { since: shown?.asOf }
    : undefined
}
/** How the window shows a machine, as `useMachineOf` says it. */
export type MachineShown = NonNullable<ReturnType<typeof useMachineOf>>["shown"]

/** {@link awayOf} `host`, the machine of `project`. */
export const useAway = (project: ProjectId, host: string | undefined) =>
  awayOf(useMachineOf(project, host)?.shown)

export function ArcAway({
  name,
  since,
  project,
  thread,
}: {
  name: string
  since: number | undefined
  project: ProjectId
  thread: string
}) {
  const now = useMinute()
  useSayWaiting(project, thread)
  const waiting = useWaiting(project, thread).length
  return (
    <p
      data-arc-away=""
      className="flex items-center gap-2.5 text-meta text-muted-foreground"
    >
      <span aria-hidden className={RULE} />
      {awayWords(name, since, waiting, now)}
      <span aria-hidden className={RULE} />
    </p>
  )
}
