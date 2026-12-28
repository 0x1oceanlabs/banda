import { CircleCheckIcon, CircleSlashIcon } from "lucide-react"
import { did, foldTitle, workOf } from "../thread/timeline"
import { useThreadAround } from "../thread/context"
import { Kinds } from "../entries/parts/WorkFold"
import { Folded } from "./folded"
import type { LineProps } from "./types"

/** What a turn that ended did before its last reply, folded into one
 * line: how long it took, what it did and how much it changed. An Arc's
 * is quieter, under its words: how long and how many files it changed,
 * and the rest as it opens (#5597). */
export function FoldLine({ line, facts }: LineProps<"fold">) {
  const { arc } = useThreadAround()
  const { turn, lines } = line
  const Icon = line.stopped ? CircleSlashIcon : CircleCheckIcon
  const done = did(workOf(lines), turn.state)
  const files = lines.reduce(
    (sum, one) => sum + (one.kind === "changes" ? one.files.length : 0),
    0
  )
  const title = foldTitle(line)
  if (arc)
    return (
      <Folded
        quiet={[
          title,
          files > 0 && (files === 1 ? "1 file" : `${files} files`),
        ]}
        title={title}
        did={done}
        line={line}
        facts={facts}
      />
    )
  return (
    <Folded
      icon={<Icon />}
      title={
        <>
          {title}
          {done.kinds.length > 0 && (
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
