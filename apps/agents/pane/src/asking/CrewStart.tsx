/**
 * The Question to start a Crew (ADR 0103, decision 30; mock 02, A):
 * Claude's own permission for its Workflow call, built from the script's
 * `meta`: its title and description, its phases with what each does, and
 * a note of what it costs. Its answers are Claude's, each with its key:
 * 1 Start, Claude's "don't ask again" as it offers it under More, and
 * `Esc` No. View script shows the script in place.
 */
import { useState } from "react"
import { UsersIcon } from "lucide-react"
import type { Choice, CrewStart } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { CrewGlyph } from "../entries/crew"
import { answersOf, numberOf } from "./asking"
import { Foot } from "./Foot"
import type { Answer } from "./Questions"
import { START_NOTE } from "../thread/crew"

export function CrewStartBody({
  start,
  choices,
  marked,
  answering,
  onAnswer,
}: {
  start: CrewStart
  choices: Choice[]
  /** The one a number in the message box marks. */
  marked?: Choice
  answering: boolean
  onAnswer: Answer
}) {
  const [script, setScript] = useState(false)
  const { title } = start
  const description = start.description?.trim()
  const { decline, main, others, kept } = answersOf(choices)
  return (
    <div data-slot="crew-start" className="mt-2 flex min-w-0 flex-col gap-2">
      <div className="flex min-w-0 items-center gap-2 whitespace-nowrap">
        <CrewGlyph state="working" />
        <span className="shrink-0 text-ui font-semibold">{title}</span>
        {description && (
          <span className="min-w-0 truncate text-meta text-muted-foreground">
            {description}
          </span>
        )}
      </div>
      {start.phases.length > 0 && (
        <ol className="flex flex-wrap items-baseline gap-x-4 gap-y-1 text-meta">
          {start.phases.map((phase) => (
            <li key={phase.index} className="flex items-baseline gap-1">
              <span className="text-sub-faint tabular-nums">{phase.index}</span>
              <span className="font-medium text-foreground">{phase.title}</span>
              {phase.detail && (
                <span className="text-muted-foreground">{phase.detail}</span>
              )}
            </li>
          ))}
        </ol>
      )}
      <p className="flex items-center gap-1 text-meta text-muted-foreground">
        <UsersIcon aria-hidden className="size-3 shrink-0 text-sub-faint" />
        {START_NOTE}
      </p>
      {script && (
        <pre
          data-slot="crew-script"
          className="max-h-48 overflow-auto rounded-control bg-foreground/5 px-3 py-2 font-mono text-code whitespace-pre-wrap"
        >
          {start.script}
        </pre>
      )}
      <Button
        variant="ghost"
        size="xs"
        aria-expanded={script}
        className="-mt-1 -ml-2 self-start font-normal text-muted-foreground"
        onClick={() => setScript(!script)}
      >
        {script ? "Hide script" : "View script"}
      </Button>
      <div className="mt-2">
        <Foot
          decline={decline}
          others={others}
          kept={kept}
          numbered={choices}
          main={
            main && {
              choice: main,
              name: "Start",
              key: numberOf(choices, main),
              onClick: () => onAnswer(main.id),
            }
          }
          marked={marked}
          answering={answering}
          onAnswer={(choice) => onAnswer(choice.id)}
        />
      </div>
    </div>
  )
}
