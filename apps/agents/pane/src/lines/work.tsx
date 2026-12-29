import { did } from "../thread/timeline"
import { Kinds } from "../entries/parts/WorkFold"
import { Folded } from "./folded"
import type { LineProps } from "./types"

/**
 * Tool calls and thoughts in a row, as one grey line that says what they
 * did (ADR 0058, decision 4): "Ran 3 commands (1 failed), edited 2
 * files". Opened, it lists them, each opening on its own.
 */
export function WorkLine(props: LineProps<"work">) {
  const { line, facts } = props
  const turn = facts.turnState(line.turn)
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
    // Its line says its kinds itself.
    <Folded {...props} quiet={[title]} />
  )
}
