import { Button } from "@banda/ui/components/button"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@banda/ui/components/input-group"
import { ChevronDownIcon, ChevronUpIcon, XIcon } from "lucide-react"

/** How many times the words show, and which is the one found now. */
export type Found = { count: number; current: number }

/** The `at`th of `count`, counted round either way. */
export function round(at: number, count: number): number {
  return count === 0 ? 0 : ((at % count) + count) % count
}

/**
 * Find in a Pane, on top of it as T3 Code's: the words, how many show
 * and which is the one found now, Previous and Next. A Task's, a
 * terminal's and a PDF's are this one. Enter goes on, Shift+Enter back,
 * Escape closes it. It floats as the chat's popups do (ADR 0058): a
 * block's corner, the popover's fill, a hairline ring and one shadow, with
 * no field's frame inside it.
 */
export function FindBar({
  field,
  query,
  found: { count, current },
  onQuery,
  onStep,
  onClose,
  label,
}: {
  field: React.RefObject<HTMLInputElement | null>
  query: string
  found: Found
  onQuery: (query: string) => void
  onStep: (by: 1 | -1) => void
  onClose: () => void
  /** What it finds in, as "Find in thread". */
  label: string
}) {
  return (
    <div
      data-find-skip
      className="absolute top-2 right-4 z-float w-72 max-w-[calc(100%-2rem)] rounded-card bg-popover text-popover-foreground shadow-float ring-1 ring-foreground/10"
    >
      <InputGroup className="border-transparent bg-transparent has-[[data-slot=input-group-control]:focus-visible]:border-transparent has-[[data-slot=input-group-control]:focus-visible]:ring-0 dark:bg-transparent">
        <InputGroupInput
          ref={field}
          value={query}
          autoFocus
          placeholder={label}
          aria-label={label}
          onChange={(event) => onQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              // Its own: not the drawer's, nor anything around it.
              event.stopPropagation()
              onClose()
            }
            if (event.key === "Enter") {
              event.preventDefault()
              onStep(event.shiftKey ? -1 : 1)
            }
          }}
        />
        <InputGroupAddon align="inline-end" className="gap-0.5">
          <span
            aria-live="polite"
            className="px-1 text-meta font-normal tabular-nums"
          >
            {!query
              ? ""
              : count === 0
                ? "No results"
                : `${current + 1} of ${count}`}
          </span>
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label="Previous match"
            disabled={count === 0}
            onClick={() => onStep(-1)}
          >
            <ChevronUpIcon />
          </Button>
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label="Next match"
            disabled={count === 0}
            onClick={() => onStep(1)}
          >
            <ChevronDownIcon />
          </Button>
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label="Close find"
            onClick={onClose}
          >
            <XIcon />
          </Button>
        </InputGroupAddon>
      </InputGroup>
    </div>
  )
}
