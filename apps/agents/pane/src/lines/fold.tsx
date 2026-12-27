import { CircleCheckIcon, CircleSlashIcon } from "lucide-react"
import { did, foldTitle, workOf } from "../thread/timeline"
import { useThreadAround } from "../thread/context"
import { Kinds } from "../entries/parts/WorkFold"
import { Folded } from "./folded"
import type { LineProps } from "./types"

/** What a turn that ended did before its last reply, folded into one
 * line: how long it took, what it did and how much it changed. An Arc's
 * is quieter, under its words: how long, and the rest as it opens
 * (#5597). */
export function FoldLine({ line, facts }: LineProps<"fold">) {
  const { arc } = useThreadAround()
  const { turn, lines } = line
  const Icon = line.stopped ? CircleSlashIcon : CircleCheckIcon
  const done = did(workOf(lines), turn.state)
  return (
    <Folded
      icon={<Icon />}
      quiet={arc}
      title={
        <>
          {foldTitle(line)}
          {!arc && done.kinds.length > 0 && (
            <>
              {" · "}
              <Kinds did={done} />
            </>
          )}
        </>
      }
      did={done}
      line={line}
      facts={facts}
    />
  )
}
