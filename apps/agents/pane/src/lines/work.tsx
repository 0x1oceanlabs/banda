import { LayersIcon } from "lucide-react"
import { did } from "../thread/timeline"
import { outcome } from "../entries/parts/calls"
import { Kinds } from "../entries/parts/WorkFold"
import { LiveTitle, WorkingIcon } from "./working"
import { Folded } from "./folded"
import { useThreadAround } from "../thread/context"
import type { LineProps } from "./types"

/**
 * Tool calls and thoughts in a row, as one line that says what they did
 * (ADR 0058, decision 4): "Ran 3 commands (1 failed), edited 2 files +38
 * −9". Opened, it lists them under one rule, each opening on its own.
 */
export function WorkLine(props: LineProps<"work">) {
  const { line, facts } = props
  const { arc } = useThreadAround()
  const turn = facts.turnState(line.turn)
  const { live } = line
  if (live) {
    const last = line.items.at(-1)?.body
    const failed = last?.kind === "tool" && outcome(last, turn) === "failed"
    const title = <LiveTitle live={live} facts={facts} failed={failed} />
    return (
      <Folded
        {...props}
        icon={<WorkingIcon />}
        quiet={arc ? [title] : undefined}
        title={title}
        did="live"
      />
    )
  }
  const done = did(line.items, turn)
  const title =
    done.kinds.length > 0 ? (
      <Kinds did={done} capital />
    ) : turn === "running" ? (
      "Working"
    ) : (
      "Worked"
    )
  return (
    <Folded
      {...props}
      icon={<LayersIcon />}
      // An Arc's is the grey line (#5698), which says its kinds itself.
      quiet={arc ? [title] : undefined}
      title={title}
      did={arc ? undefined : done}
    />
  )
}
