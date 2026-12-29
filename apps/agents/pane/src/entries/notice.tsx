/** A notice: something the Thread says about itself. One of a Task, as an
 * Arc's wake, is followed by that Task's title (#4613). In an Arc's chat
 * it is the grey line, and the one that opened a turn no Person did says
 * that the Arc came by itself, and when, before its own words (#5597,
 * #5698). */
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { fullDate } from "@banda/ui/lib/words"
import { InfoIcon } from "lucide-react"
import { Quiet } from "../lines/quiet"
import { useThreadAround } from "../thread/context"
import { NoticeTask } from "./parts/NoticeTask"
import type { EntryProps } from "./types"

/** How the engine's notice of a Task made an Arc begins (`memory.rs`). */
const NOW_AN_ARC = "Now an Arc, "

export function NoticeEntry({ item, came }: EntryProps<"notice">) {
  const { arc } = useThreadAround()
  const { text, task } = item.body
  if (arc) {
    // What it is, when, and the rest: that it came by itself, or the two
    // parts of Banda's word that it is an Arc now. Another's words are
    // whole, before their time.
    const [what, rest] = came
      ? ["Came by itself", text]
      : text.startsWith(NOW_AN_ARC)
        ? ["Now an Arc", text.slice(NOW_AN_ARC.length)]
        : [text]
    return (
      <Quiet
        parts={[what, <Time at={item.at} />, rest]}
        act={task && <NoticeTask thread={task} />}
      />
    )
  }
  return (
    <Trace>
      <TraceLine>
        <TraceIcon>
          <InfoIcon />
        </TraceIcon>
        <TraceTitle className="whitespace-normal">{text}</TraceTitle>
        {task && <NoticeTask thread={task} />}
      </TraceLine>
    </Trace>
  )
}

/** The clock's time in a line, with its date under the pointer. */
export function Time({ at }: { at: number }) {
  const { clock } = useThreadAround()
  return (
    <time
      className="tabular-nums"
      dateTime={new Date(at).toISOString()}
      title={fullDate(at)}
    >
      {clock(at)}
    </time>
  )
}
