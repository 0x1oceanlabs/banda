import { LayersIcon } from "lucide-react"
import { holds } from "../thread/findIn"
import { did } from "../thread/timeline"
import { outcome } from "../entries/parts/calls"
import { Command } from "../entries/parts/ToolCall"
import { Kinds } from "../entries/parts/WorkFold"
import { LiveTitle, WorkingIcon } from "./working"
import { Folded } from "./folded"
import type { LineProps } from "./types"

/**
 * Tool calls and thoughts in a row, as one line that says what they did
 * (ADR 0058, decision 4): "Ran 3 commands (1 failed), edited 2 files +38
 * −9". Opened, it lists them under one rule, each opening on its own.
 */
export function WorkLine({ line, facts }: LineProps<"work">) {
  const turn = facts.turnState(line.turn)
  const { live } = line
  const done = live ? undefined : did(line.items, turn)
  const last = line.items.at(-1)?.body
  const failed = last?.kind === "tool" && outcome(last, turn) === "failed"
  // A single command with no output has nothing to open inside the
  // list. Reveal the whole command directly under its live title.
  const call = live?.doing
  const command =
    line.items.length === 1 &&
    call?.kind === "calling" &&
    last?.kind === "tool" &&
    last.tool === "execute" &&
    !last.output &&
    !last.more &&
    last.content.length === 0
      ? (call.said.command ?? call.said.subject)
      : undefined
  return (
    <Folded
      icon={live ? <WorkingIcon /> : <LayersIcon />}
      title={
        live ? (
          <LiveTitle live={live} facts={facts} failed={failed} />
        ) : done && done.kinds.length > 0 ? (
          <Kinds did={done} capital />
        ) : turn === "running" ? (
          "Working"
        ) : (
          "Worked"
        )
      }
      did={done}
      found={holds(line, facts.finding)}
      lines={line.items.map((item) => ({ kind: "item", item }))}
      facts={facts}
    >
      {command ? <Command command={command} /> : null}
    </Folded>
  )
}
