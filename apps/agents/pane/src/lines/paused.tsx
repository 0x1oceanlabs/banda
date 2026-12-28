/** An Arc's turn its usage limit stopped, while it goes on by itself: one
 * quiet line, whose words go on now, where an account has room, and whose
 * chevron opens to every way there is (#5644). */
import type { ReactNode } from "react"
import type { TurnView } from "@banda/contract/agents"
import { useThreadAround } from "../thread/context"
import type { Moves } from "../thread/moves"
import { GoOnNow } from "./limit"
import { useOpens } from "./opens"
import { Quiet } from "./quiet"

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
  const { clock } = useThreadAround()
  const [row, opens] = useOpens(false, true)
  return (
    <Quiet
      ref={row}
      parts={[`Paused until ${clock(until, now)}`, "goes on by itself"]}
      act={
        <GoOnNow turn={turn} moves={moves} busy={busy}>
          <span aria-hidden>·</span>
        </GoOnNow>
      }
      opens="Ways to go on"
      {...opens}
    >
      {children}
    </Quiet>
  )
}
