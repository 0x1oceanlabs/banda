/** The Agent's thought, folded under how long it took. */
import { Markdown } from "@banda/ui/components/markdown"
import {
  Trace,
  TraceCollapsible,
  TraceCollapsibleContent,
  TraceCollapsibleTrigger,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { duration } from "@banda/ui/lib/words"
import { BrainIcon } from "lucide-react"
import { useState } from "react"
import { Quiet } from "../lines/quiet"
import { useThreadAround } from "../thread/context"
import type { EntryProps } from "./types"

export function ThoughtEntry({
  item,
  live,
  took,
  found = false,
}: EntryProps<"thought">) {
  const [open, setOpen] = useState(false)
  const { arc } = useThreadAround()
  const title = live
    ? "Thinking"
    : took !== undefined && took >= 1000
      ? `Thought for ${duration(took)}`
      : "Thought"
  const thought = (
    <Markdown streaming={live} className="text-muted-foreground">
      {item.body.text}
    </Markdown>
  )
  // In an Arc's talk it is the grey line (#5698).
  if (arc)
    return (
      <Quiet parts={[title]} open={open || found} onOpenChange={setOpen}>
        {thought}
      </Quiet>
    )
  return (
    <Trace>
      <TraceCollapsible open={open || found} onOpenChange={setOpen}>
        <TraceCollapsibleTrigger>
          <TraceLine status={live ? "running" : undefined}>
            <TraceIcon>
              <BrainIcon />
            </TraceIcon>
            <TraceTitle>{title}</TraceTitle>
          </TraceLine>
        </TraceCollapsibleTrigger>
        <TraceCollapsibleContent inset>{thought}</TraceCollapsibleContent>
      </TraceCollapsible>
    </Trace>
  )
}
