import { useThreadAround } from "../thread/context"
import { did, didWords, foldTitle, workOf } from "../thread/timeline"
import { outcome } from "../entries/parts/calls"
import { Folded } from "./folded"
import { LiveTitle } from "./working"
import type { LineProps } from "./types"

/** What a turn that ended did for its reply, folded into one grey line
 * under its words, and the rest as it opens (#5597). A Task's says how
 * long it took and what it did, "Worked for 2m · read 6 files, edited 3
 * files" (#5716), the time alone where it did nothing; an Arc's the time
 * alone. */
export function FoldLine({ line, facts }: LineProps<"fold">) {
  const { turn, lines, live } = line
  const done = did(workOf(lines), turn.state)
  const files = lines.reduce(
    (sum, one) => sum + (one.kind === "changes" ? one.files.length : 0),
    0
  )
  const title = foldTitle(line)
  const { arc } = useThreadAround()
  const changed = files > 0 && (files === 1 ? "1 file" : `${files} files`)
  // While its turn runs it carries the clock and the step, and opens to
  // the steps so far.
  if (live) {
    const last = workOf(lines).at(-1)?.body
    const failed =
      last?.kind === "tool" && outcome(last, turn.state) === "failed"
    return (
      <Folded
        quiet={[<LiveTitle live={live} facts={facts} failed={failed} />]}
        line={line}
        facts={facts}
      />
    )
  }
  return (
    <Folded
      quiet={[title, !arc && (didWords(done) || changed)]}
      did={done}
      line={line}
      facts={facts}
    />
  )
}
