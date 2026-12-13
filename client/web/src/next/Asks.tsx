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
import { tileInFront } from "@banda/ui/pane"
import { useEffect, useRef } from "react"
import { useLabel } from "../registry"
import { answer, type Asked } from "../window/closing"

/** Where the question stands: under the Pane's tab, or with none, as
 * for a Pane alone, under its head's buttons, where its × is. */
const anchorOf = (entry: string) => () =>
  document.querySelector(
    `[data-next-card] [role="tab"][data-pane="${CSS.escape(entry)}"]`
  ) ??
  document.querySelector(
    `[data-tile="${CSS.escape(entry)}"] [data-slot="pane-buttons"]`
  )

export function Asks({ asked }: { asked: Asked }) {
  // What it ends now: a program that ended while the question stood
  // takes the question with it.
  const ends = useLabel(asked.entry)?.ends
  useEffect(() => {
    if (ends === undefined) answer(false)
  }, [ends])
  const close = useRef<HTMLButtonElement>(null)
  if (ends === undefined) return null
  return (
    <Popover
      open
      onOpenChange={(open, details) => {
        if (open) return
        answer(false)
        // A press elsewhere put the focus where it went.
        if (details.reason !== "outside-press")
          tileInFront()?.focus({ preventScroll: true })
      }}
    >
      <PopoverContent
        role="alertdialog"
        aria-label="Close this Pane?"
        anchor={anchorOf(asked.entry)}
        align="start"
        className="w-auto max-w-80 gap-2"
        initialFocus={close}
        finalFocus={false}
      >
        <p className="min-w-0">
          <b className="font-medium">{ends}</b> still runs. Closing ends it.
        </p>
        <div className="flex justify-end gap-1.5">
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              answer(false)
              tileInFront()?.focus({ preventScroll: true })
            }}
          >
            Keep <Kbd>Esc</Kbd>
          </Button>
          <Button ref={close} size="sm" onClick={() => answer(true)}>
            Close <Kbd>⏎</Kbd>
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  )
}
