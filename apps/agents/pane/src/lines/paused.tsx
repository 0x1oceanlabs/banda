/** An Arc's turn its usage limit stopped, while it goes on by itself: one
 * quiet line, whose words go on now, where an account has room, and whose
 * chevron opens to every way there is (#5644). */
import type { ReactNode } from "react"
import type { TurnView } from "@banda/contract/agents"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import {
  Trace,
  TraceCollapsible,
  TraceCollapsibleContent,
  TraceCollapsibleTrigger,
} from "@banda/ui/components/trace"
import { clock } from "@banda/core/react"
import type { Moves } from "../thread/moves"
import { GoOnNow } from "./limit"
import { useOpens } from "./opens"

export function PausedLine({
  until,
  now,
  turn,
  moves,
  busy,
  children,
}: {
  until: number
  now: number
  turn: TurnView
  moves: Moves | undefined
  busy: boolean
  children: ReactNode
}) {
  const [row, opens] = useOpens(false, true)
  return (
    <Trace ref={row} className="scroll-my-16">
      <TraceCollapsible {...opens}>
        <div className="flex min-h-6 max-w-full items-center gap-1 text-meta text-muted-foreground">
          <span className="min-w-0 text-pretty">
            Paused until {clock(until, now)}, then goes on by itself
          </span>
          <GoOnNow turn={turn} moves={moves} busy={busy}>
            <span aria-hidden>·</span>
          </GoOnNow>
          <TraceCollapsibleTrigger
            aria-label="Ways to go on"
            className="size-6 shrink-0 justify-center"
            onClick={(event) => {
              if (!opens.open) stopFollowing(event.currentTarget)
            }}
          />
        </div>
        <TraceCollapsibleContent>{children}</TraceCollapsibleContent>
      </TraceCollapsible>
    </Trace>
  )
}
