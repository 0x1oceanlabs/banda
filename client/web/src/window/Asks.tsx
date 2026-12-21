/**
 * The card's one question before a Pane closes (#2742, row 56): under
 * the Pane's tab, "pnpm dev still runs. Closing ends it.", Keep (Esc)
 * or Close (Enter). Whether to ask is `window/closing.ts`'s; this draws
 * the question and gives the answer back. The keys are the question's
 * while it stands, and the tile's again after.
 */
import { Button } from "@banda/ui/components/button"
import { Kbd } from "@banda/ui/components/kbd"
import { Popover, PopoverContent } from "@banda/ui/components/popover"
import { keyLabel } from "@banda/ui/lib/keys"
import { tileInFront } from "@banda/ui/pane"
import { useEffect, useEffectEvent, useMemo, useRef } from "react"
import { useLabel } from "../registry"
import type { Asked, Closing } from "./closing"

/** Where the question stands: under the Pane's tab, in the card or a
 * Task's own window, or with none, as for a Pane alone, under its head,
 * from its name: the head's right end is where the toasts stand, as
 * "Archived" does when an archive asks. */
const anchorOf = (entry: string) => () =>
  document.querySelector(
    `:is([data-next-card], [data-popped-task]) [role="tab"][data-pane="${CSS.escape(entry)}"]`
  ) ??
  document.querySelector(
    `[data-tile="${CSS.escape(entry)}"] header[data-handle]`
  )

export function Asks({ asked, closing }: { asked: Asked; closing: Closing }) {
  // The Pane stays, and the keys are its tile's again, or the next
  // question's (#4763).
  const keep = () => {
    closing.answer(false)
    if (!closing.get()) tileInFront()?.focus({ preventScroll: true })
  }
  // What it ends now: a program that ended while the question stood
  // takes the question with it. Drawn again as the Pane says another.
  useLabel(asked.entry)
  const ends = closing.endsOf(asked.entry)
  // Each one shown is asked anew: the next one's may have ended too.
  const gone = useEffectEvent(keep)
  useEffect(() => {
    if (ends === undefined) gone()
  }, [ends, asked.entry])
  const close = useRef<HTMLButtonElement>(null)
  // Whether the Person went elsewhere from the question before this one:
  // this one then leaves the keys where they went.
  const away = useRef(false)
  const anchor = useMemo(() => anchorOf(asked.entry), [asked.entry])
  if (ends === undefined) return null
  return (
    // One for each question: it takes the keys as it opens.
    <Popover
      key={asked.entry}
      open
      onOpenChange={(open, details) => {
        if (open) return
        // Esc keeps it. Whatever else took the question away, a press
        // elsewhere or a key that moved the focus, put the focus where
        // it went.
        if (details.reason === "escape-key") return keep()
        away.current = true
        closing.answer(false)
      }}
    >
      {/* A dialog, so the window's keys rest while it stands. */}
      <PopoverContent
        aria-label="Close this Pane?"
        anchor={anchor}
        align="start"
        initialFocus={() => {
          const went = away.current
          away.current = false
          return went ? false : close.current
        }}
        finalFocus={false}
      >
        <p className="min-w-0">
          <b className="font-medium">{ends}</b> still runs. Closing ends it.
        </p>
        <div className="flex justify-end gap-1.5">
          <Button variant="outline" size="sm" onClick={keep}>
            Keep <Kbd>{keyLabel({ code: "Escape" })}</Kbd>
          </Button>
          <Button
            ref={close}
            size="sm"
            onClick={() => closing.answer(true)}
            // An Enter held down answers this question, not the next too.
            onKeyDown={(event) => {
              if (event.repeat && event.key === "Enter") event.preventDefault()
            }}
          >
            Close{" "}
            {/* On the primary button, in its own colour: the cap's
             * muted ones are the text's, which the button is. */}
            <Kbd className="border-primary-foreground/25 bg-primary-foreground/15 text-primary-foreground">
              {keyLabel({ code: "Enter" })}
            </Kbd>
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  )
}
