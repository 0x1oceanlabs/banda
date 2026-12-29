/** The Agent's thought, folded under how long it took. */
import { Markdown } from "@banda/ui/components/markdown"
import { duration } from "@banda/ui/lib/words"
import { useState } from "react"
import { Quiet } from "../lines/quiet"
import type { EntryProps } from "./types"

export function ThoughtEntry({
  item,
  live,
  took,
  found = false,
}: EntryProps<"thought">) {
  const [open, setOpen] = useState(false)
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
  // The grey line of the talk (#5698).
  return (
    <Quiet parts={[title]} open={open || found} onOpenChange={setOpen}>
      {thought}
    </Quiet>
  )
}
