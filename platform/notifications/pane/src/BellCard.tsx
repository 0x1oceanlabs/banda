/**
 * The last notices, in the bell's card on the Bar under Quiet (ADR 0048,
 * decision 3, as amended on 2026-12-19; #4436): what fills the Window's
 * Slot `bar.bell`. The newest first, a row each, with its Mark, its code
 * line and words, and its buttons.
 *
 *   in    recent   the last notices, five at most, kept in the window's
 *                  own storage (`recent.ts`), read as the card opens
 *   draws a row for each, or "Nothing yet" with none, and puts away the
 *         window's toasts on screen
 *   runs  a row's button's action, or what a click on the row
 *         opens, as its toast did; then the card closes
 */
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Button as Pressed } from "@banda/ui/components/button"
import { MENU_BUTTON, MENU_LABEL } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import type { BellProps } from "@banda/ui/slots"
import { useRun } from "@banda/core/react"
import { toast } from "@banda/ui/components/sonner"
import { useEffect, useState } from "react"
import { recentNow } from "./recent"
import { type Button, clicked, type Told } from "./told"

/** The last notices, as the top of this file says. */
export function Recent({ close }: BellProps) {
  const run = useRun()
  // As they were when the card opened.
  const [last] = useState(() => [...recentNow()].reverse())
  // The window's toasts are among the last: they show once, here, and do
  // not cover the card.
  useEffect(() => void toast.dismiss(), [])
  const go = (button: Button) => {
    run(button.action, button.args)
    close()
  }
  return (
    <section aria-label="The last notifications" className="flex flex-col">
      <h3 className={MENU_LABEL}>Recent</h3>
      {last.length === 0 ? (
        <p className="px-2 pb-1.5 text-meta text-muted-foreground">
          Nothing yet. What still waits for you is in the sidebar.
        </p>
      ) : (
        last.map((told) => <Notice key={told.key} told={told} go={go} />)
      )}
    </section>
  )
}

/** One notice: a click on it opens what it tells of, its buttons do their
 * own, on a line below its words so they keep the card's width. */
function Notice({ told, go }: { told: Told; go: (button: Button) => void }) {
  const opens = clicked(told)
  return (
    <div className="flex flex-col">
      <button
        type="button"
        disabled={!opens}
        onClick={() => opens && go(opens)}
        className={cn(MENU_BUTTON, "min-w-0 items-start")}
      >
        <BandaMark
          variant="agent"
          state={told.kind}
          playful={0}
          className="mt-0.5 size-4"
        />
        <span className="flex min-w-0 flex-col">
          <span className="line-clamp-2 font-medium wrap-anywhere">
            {told.title}
            {told.project && (
              <span className="font-normal text-muted-foreground">
                {" "}
                · {told.project}
              </span>
            )}
          </span>
          {told.code && (
            <span className="truncate font-mono text-meta text-muted-foreground">
              {told.code}
            </span>
          )}
          {told.body && (
            <span className="line-clamp-3 text-meta wrap-anywhere whitespace-pre-line text-muted-foreground">
              {told.body}
            </span>
          )}
        </span>
      </button>
      {told.buttons.length > 0 && (
        // Under the words, past the Mark.
        <div className="flex flex-wrap gap-1 pb-1.5 pl-8">
          {told.buttons.map((button) => (
            <Pressed
              key={button.label}
              variant="outline"
              size="xs"
              onClick={() => go(button)}
            >
              {button.label}
            </Pressed>
          ))}
        </div>
      )}
    </div>
  )
}
