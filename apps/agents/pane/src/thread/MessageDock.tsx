/** The place for a message, or for Reopen while a Task is closed (#3425). */
import { type ReactNode, type Ref, useCallback } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { useNow } from "@banda/ui/hooks/use-now"
import { useRead } from "@banda/ui/hooks/use-read"
import { cn } from "@banda/ui/lib/utils"
import { ago } from "@banda/ui/lib/words"
import { CircleSlashIcon, RotateCcwIcon } from "lucide-react"
import { StopButton } from "../composer/SendButton"
import { Docked } from "../entries/parts/Card"
import { mark, useSending } from "../list/sent"
import { CHAT } from "./chat-layout"

type Task = {
  engine: Engine
  project: ProjectId
  listed: ListedThread
  onStop?: () => void
}

export function MessageDock({
  ref,
  engine,
  project,
  closed,
  onStop,
  covered,
  children,
}: Omit<Task, "listed"> & {
  ref: Ref<HTMLDivElement>
  closed?: ListedThread
  covered: boolean
  children: ReactNode
}) {
  return (
    <div
      ref={ref}
      data-chat
      data-dock="tile"
      inert={covered}
      className={cn(CHAT.composer, covered && "invisible")}
    >
      {closed ? (
        <Closed
          engine={engine}
          project={project}
          listed={closed}
          onStop={onStop}
        />
      ) : (
        children
      )}
    </div>
  )
}

/** A member may have left since closing it. The Task stays closed even
 * when its host no longer has the name to show. */
function Closed({ engine, project, listed, onStop }: Task) {
  const members = useRead(
    useCallback(() => engine.call("members.list", {}), [engine])
  )
  const now = useNow(60_000)
  const sending = useSending(engine)[listed.id]?.archived
  const { archived } = listed
  if (!archived?.by) return null
  const member =
    members.state === "ready"
      ? members.value.find((one) => one.person === archived.by)
      : undefined
  const who = member?.you
    ? "you"
    : member?.name || (member?.owner && "the owner")
  return (
    <Docked
      label="Closed"
      className="flex items-center gap-2 py-1.5 pr-1.5 pl-4"
    >
      <CircleSlashIcon className="size-3.75 shrink-0 text-muted-foreground" />
      <span className="min-w-0 flex-1 truncate">
        {who ? `Closed by ${who}` : "Closed for everyone"}
        <span className="text-muted-foreground">
          {" "}
          · {ago(archived.at, now)}
        </span>
      </span>
      {listed.can?.reopen && (
        <Button
          variant="outline"
          size="xs"
          disabled={!!sending}
          onClick={() =>
            void mark(engine, project, listed.id, {
              archived: false,
              scope: "everyone",
            })
          }
        >
          <RotateCcwIcon />
          Reopen
        </Button>
      )}
      {onStop && <StopButton onStop={onStop} />}
    </Docked>
  )
}
