/**
 * The card's one question before a Pane closes (#2742, row 56): a bar
 * under the tabs, "pnpm dev still runs. Closing ends it.", Keep (Esc)
 * or Close (Enter). Whether to ask is `window/closing.ts`'s; this draws
 * the question for the Pane in front and gives the answer back. The
 * keys are the bar's while it stands, and the tile's again after.
 */
import { Button } from "@banda/ui/components/button"
import { tileInFront } from "@banda/ui/pane"
import { useEffect, useRef } from "react"
import { useLabel } from "../registry"
import { answer, type Asked } from "../window/closing"

export function Asks({ asked }: { asked: Asked }) {
  // What it ends now: a program that ended while the question stood
  // takes the question with it.
  const ends = useLabel(asked.entry)?.ends
  useEffect(() => {
    if (ends === undefined) answer(false)
  }, [ends])
  const close = useRef<HTMLButtonElement>(null)
  useEffect(() => close.current?.focus({ preventScroll: true }), [asked])
  if (ends === undefined) return null
  const keep = () => {
    answer(false)
    tileInFront()?.focus({ preventScroll: true })
  }
  return (
    <div
      role="alertdialog"
      aria-label="Close this Pane?"
      className="absolute inset-x-2 top-11 z-raised ml-auto flex w-fit items-center gap-2 rounded-card bg-popover py-1.5 pr-1.5 pl-3 text-ui text-popover-foreground shadow-float ring-1 ring-foreground/10"
      onKeyDown={(event) => {
        if (event.key !== "Escape") return
        event.stopPropagation()
        keep()
      }}
    >
      <p className="min-w-0 truncate">
        <b className="font-medium">{ends}</b> still runs. Closing ends it.
      </p>
      <Button variant="ghost" size="sm" className="shrink-0" onClick={keep}>
        Keep
      </Button>
      <Button
        ref={close}
        variant="destructive"
        size="sm"
        className="shrink-0"
        onClick={() => answer(true)}
      >
        Close
      </Button>
    </div>
  )
}
