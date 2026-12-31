import { useEffect, useEffectEvent } from "react"
import { KeyCaps } from "@banda/ui/components/kbd"
import {
  Suggestion,
  SuggestionList,
  Suggestions,
} from "@banda/ui/components/suggestions"
import type { Act } from "./menu"
import { Sign } from "./rows"

/** What can be done with the row `of`, over the list's corner, with a
 * field of its own that finds among them. */
export function ActList({
  of,
  acts,
  chosen,
  words,
  onType,
  onKeyDown,
  onHover,
  onChoose,
  onGone,
}: {
  of: string
  acts: Act[]
  chosen: number
  words: string
  onType: (words: string) => void
  onKeyDown: (event: React.KeyboardEvent) => void
  onHover: (index: number) => void
  onChoose: (act: Act) => void
  /** Gives the keys back to the menu's own field, while the menu stays. */
  onGone: () => void
}) {
  const gone = useEffectEvent(onGone)
  useEffect(() => () => gone(), [])
  const optionId = (index: number) => `banda-menu-act-${index}`
  useEffect(() => {
    document
      .getElementById(optionId(chosen))
      ?.scrollIntoView({ block: "nearest" })
  }, [chosen])
  return (
    <Suggestions className="absolute right-3 bottom-14 max-h-[calc(100%-4rem)] w-76 max-w-[calc(100%-1.5rem)] animate-in overflow-hidden p-0 duration-(--dur-fast) fade-in-0 slide-in-from-bottom-1">
      <div className="truncate px-4 pt-3 pb-1 text-meta font-medium text-muted-foreground">
        {of}
      </div>
      <SuggestionList
        id="banda-menu-acts"
        aria-label="Actions"
        className="min-h-0 flex-1 overflow-y-auto p-2 pt-0"
      >
        {acts.map((act, index) => (
          <Suggestion
            key={act.row.id + act.title}
            id={optionId(index)}
            selected={index === chosen}
            onMouseMove={() => index !== chosen && onHover(index)}
            // The second of a double click would land on what the first did.
            onClick={(event) => event.detail < 2 && onChoose(act)}
            className="group/row"
          >
            <Sign small>{act.icon}</Sign>
            <span className="min-w-0 flex-1 truncate">{act.title}</span>
            {act.key && (
              <KeyCaps
                keyOf={act.key}
                className="shrink-0 text-muted-foreground"
              />
            )}
          </Suggestion>
        ))}
      </SuggestionList>
      <input
        autoFocus
        value={words}
        onChange={(event) => onType(event.currentTarget.value)}
        onKeyDown={onKeyDown}
        placeholder="Search actions"
        aria-label="Search actions"
        aria-controls="banda-menu-acts"
        aria-activedescendant={acts.length > 0 ? optionId(chosen) : undefined}
        className="h-11 shrink-0 border-t bg-transparent px-4 text-ui outline-none placeholder:text-muted-foreground"
      />
    </Suggestions>
  )
}
