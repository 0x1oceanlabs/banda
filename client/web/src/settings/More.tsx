/**
 * A section's foot (ADR 0149, decision 3): the keys its files hold that
 * it does not draw, and the two ways to them.
 */
import { CARD_GROUND } from "@banda/ui/components/card"
import { cn } from "@banda/ui/lib/utils"
import { Button } from "@banda/ui/components/button"
import { SparklesIcon } from "lucide-react"
import { OpenFile } from "./OpenFile"

/** What the Apps' usual Action, a new Task, asks its Agent, to change
 * `file` for the Person (ADR 0149, decision 3): the Agent asks what, and
 * sets it. */
export const askFor = (file: string) =>
  `I want to change Banda's settings in ${file}. Read the Banda skill on it, ask me what I want to change, then set it with the settings tools.`

/** How many keys its files hold that the section does
 * not draw, and the two ways to them. */
export function More({
  files,
  count,
  onAsk,
}: {
  files: string[]
  count: number
  onAsk?: (files: string) => void
}) {
  const named = files.join(" and ")
  return (
    <div
      data-settings-more=""
      className={cn(
        CARD_GROUND,
        "flex flex-wrap items-center gap-x-3 gap-y-2 px-3 py-3"
      )}
    >
      <SparklesIcon className="size-4 shrink-0 text-muted-foreground" />
      {/* As wide as its words need: the buttons go under it before
          they squeeze it. */}
      <div className="min-w-72 flex-1">
        <p className="text-ui font-medium">Want something finer?</p>
        <p className="text-meta text-muted-foreground">
          {count} more {count === 1 ? "key lives" : "keys live"} in {named}. Say
          what you want, and an Agent sets it.
        </p>
      </div>
      <div className="ml-auto flex items-center gap-2">
        {files.map((file) => (
          <OpenFile key={file} file={file} words={`Open ${file}`} />
        ))}
        {onAsk && (
          <Button size="sm" onClick={() => onAsk(named)}>
            Ask an Agent
          </Button>
        )}
      </div>
    </div>
  )
}
