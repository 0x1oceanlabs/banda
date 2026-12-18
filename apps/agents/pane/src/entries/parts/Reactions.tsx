/**
 * A Person's reactions to a message in an Arc's chat (#2742, rows 68 and
 * 81): React under the pointer opens the six the engine knows, and each
 * set stands under its message as a chip with its count. The Person's own
 * chip takes theirs back. The engine keeps them (`agents.react`), and the
 * Agent reads them with its next turn.
 */
import { useState } from "react"
import { SmilePlusIcon } from "lucide-react"
import { REACTIONS, type Reaction } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { cn } from "@banda/ui/lib/utils"

/** Sets the Person's `emoji` on the message, or takes it back. */
export type Reacts = (emoji: string, on: boolean) => void

/** React: the six, under the pointer. */
export function ReactButton({ onReact }: { onReact: Reacts }) {
  const [open, setOpen] = useState(false)
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label="React"
            title="React"
          />
        }
      >
        <SmilePlusIcon />
      </PopoverTrigger>
      <PopoverContent
        align="start"
        side="top"
        aria-label="Reactions"
        className="w-auto flex-row gap-0.5 p-1"
      >
        {REACTIONS.map((emoji) => (
          <Button
            key={emoji}
            variant="ghost"
            size="icon-sm"
            aria-label={emoji}
            onClick={() => {
              onReact(emoji, true)
              setOpen(false)
            }}
          >
            {emoji}
          </Button>
        ))}
      </PopoverContent>
    </Popover>
  )
}

/** The reactions set on a message, a chip for each emoji with its count,
 * in the order of the six; the Person's own pressed, which takes it back. */
export function Reactions({
  reactions,
  align,
  onReact,
}: {
  reactions: Reaction[]
  align: "start" | "end"
  onReact?: Reacts
}) {
  const shown = REACTIONS.flatMap((emoji) => {
    const set = reactions.filter((one) => one.emoji === emoji)
    if (set.length === 0) return []
    const mine = set.some((one) => one.by.kind === "person")
    return [{ emoji, count: set.length, mine }]
  })
  if (shown.length === 0) return null
  return (
    <div
      data-slot="reactions"
      className={cn(
        "flex flex-wrap gap-1",
        align === "end" ? "self-end" : "self-start"
      )}
    >
      {shown.map(({ emoji, count, mine }) => (
        <Button
          key={emoji}
          variant={mine ? "secondary" : "outline"}
          size="xs"
          aria-pressed={mine}
          aria-label={`${emoji} ${count}`}
          disabled={!onReact}
          onClick={() => onReact?.(emoji, !mine)}
        >
          {emoji} {count}
        </Button>
      ))}
    </div>
  )
}
