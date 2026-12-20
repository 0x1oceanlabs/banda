/** A notice: something the Thread says about itself. One of a Task, as an
 * Arc's wake, is followed by that Task's title (#4613). */
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { InfoIcon } from "lucide-react"
import { NoticeTask } from "./parts/NoticeTask"
import type { EntryProps } from "./types"

export function NoticeEntry({ item }: EntryProps<"notice">) {
  const { text, task } = item.body
  return (
    <Trace>
      <TraceLine>
        <TraceIcon>
          <InfoIcon />
        </TraceIcon>
        <TraceTitle className="whitespace-normal">{text}</TraceTitle>
        {task && <NoticeTask thread={task.thread} />}
      </TraceLine>
    </Trace>
  )
}
