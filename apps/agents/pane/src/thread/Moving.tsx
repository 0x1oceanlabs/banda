/**
 * The Thread's quiet line about its move (ADR 0125, decision 2), above
 * the composer: that it moves when its turn ends, with Move now, which
 * stops the turn as Stop does; how far it is carried; and Cancel, until
 * the other machine unpacks it. Its engine says it (`agents.moving`), so
 * every window and device shows the same, whichever asked. A move that
 * could not go on leaves the line, and the Thread says why in a line of
 * its own.
 */
import { useEffect, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Moving, ThreadId } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { FolderInputIcon } from "lucide-react"
import { cn } from "@banda/ui/lib/utils"
import { DOCK_LINE, Docked } from "../entries/parts/Card"
import { sized } from "../list/moving"

/** The move `thread` waits for or is in, as its engine says it now; none
 * for one that moves nowhere, and on an engine from before the stream. */
export function useMoving(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId | null
): Moving | undefined {
  const [heard, setHeard] = useState<{ of: Engine; all: readonly Moving[] }>()
  useEffect(() => {
    if (thread === null) return
    return engine.stream(
      project,
      "agents.moving",
      {},
      (all) => setHeard({ of: engine, all }),
      () => setHeard(undefined)
    )
    // One stream for the Project's moves, whichever Thread is shown.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [engine, project, thread === null])
  return heard?.of === engine
    ? heard.all.find((one) => one.thread === thread)
    : undefined
}

/** Where it goes: "Work on devbox". */
const whereOf = ({ name, machine }: Moving) =>
  `${name ?? "another Project"}${machine ? ` on ${machine}` : ""}`

export function MovingLine({
  moving,
  working,
  busy,
  onMoveNow,
  onCancel,
}: {
  moving: Moving
  /** Its turn runs: the move waits for it to end. */
  working: boolean
  busy: boolean
  onMoveNow: () => void
  onCancel: () => void
}) {
  const { step, done, of, machine } = moving
  const where = <span className="text-foreground">{whereOf(moving)}</span>
  const part = of > 0 ? Math.min(1, done / of) : 0
  return (
    <Docked label="Move" className={cn(DOCK_LINE, "flex-wrap gap-y-0")}>
      {/* Where the line is too narrow for both, as on a phone, the words
          keep the first row whole and what acts takes the next. The sign
          and the words stand on `DOCK_LINE`'s columns. */}
      <span
        aria-live="polite"
        className="flex min-w-56 flex-1 items-center gap-4 py-1 text-muted-foreground"
      >
        <FolderInputIcon className="size-4 shrink-0" />
        <span className="min-w-0">
          {step === "arriving" ? (
            `Arriving on ${machine ?? "its Project"}…`
          ) : step === "waiting" && working ? (
            <>Moves to {where} when its turn ends</>
          ) : (
            <>Moving to {where}</>
          )}
        </span>
      </span>
      <span className="ml-auto flex shrink-0 items-center gap-2">
        {step === "carrying" && of > 0 && (
          <span className="flex items-center gap-2 text-meta text-muted-foreground tabular-nums">
            {sized(done)} of {sized(of)}
            <span
              role="progressbar"
              aria-label="How far the move is"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(part * 100)}
              className="block h-1 w-24 overflow-hidden rounded-full bg-foreground/10"
            >
              <span
                className="block h-full rounded-full bg-foreground/60"
                style={{ width: `${part * 100}%` }}
              />
            </span>
          </span>
        )}
        {step === "waiting" && working && (
          <Button
            variant="outline"
            size="xs"
            disabled={busy}
            onClick={onMoveNow}
          >
            Move now
          </Button>
        )}
        {/* Once the other machine unpacks, it goes through. */}
        {step !== "arriving" && (
          <Button
            variant="outline"
            size="xs"
            disabled={busy}
            onClick={onCancel}
          >
            Cancel
          </Button>
        )}
      </span>
    </Docked>
  )
}
