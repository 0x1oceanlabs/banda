/** A notice: something the Thread says about itself. One of a Task, as an
 * Arc's wake, is followed by that Task's title (#4613). In an Arc's chat
 * the one that opened a turn no Person did says that the Arc came by
 * itself, and when, before its own words (#5597). */
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { clock } from "@banda/core/react"
import { cn } from "@banda/ui/lib/utils"
import { fullDate } from "@banda/ui/lib/words"
import { InfoIcon } from "lucide-react"
import { useThreadAround } from "../thread/context"
import { NoticeTask } from "./parts/NoticeTask"
import type { EntryProps } from "./types"

export function NoticeEntry({ item, came }: EntryProps<"notice">) {
  const { arc } = useThreadAround()
  const { text, task } = item.body
  const itself = arc && came
  return (
    <Trace>
      <TraceLine className={cn(itself && "text-meta")}>
        {!itself && (
          <TraceIcon>
            <InfoIcon />
          </TraceIcon>
        )}
        <TraceTitle className="whitespace-normal">
          {itself && <CameByItself at={item.at} />}
          {text}
        </TraceTitle>
        {task && <NoticeTask thread={task} />}
      </TraceLine>
    </Trace>
  )
}

/** "Came by itself · 14:06 · ", before why an Arc did. */
export function CameByItself({ at }: { at: number }) {
  return (
    <>
      Came by itself · <Time at={at} />
      {" · "}
    </>
  )
}

/** The clock's time in a line, with its date under the pointer. */
export function Time({ at }: { at: number }) {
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
