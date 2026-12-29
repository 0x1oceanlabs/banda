/** The one sign for "asks you" (#5714, rule 1): the Mark's orange
 * triangle, 14 px in a place of 16, whoever asks, an Agent or its
 * sub-agent. */
import { ThreadMark } from "@banda/ui/components/banda-mark"

/** A Mark of no Thread: it asks, and keeps one rhythm. */
const ASKS = { id: "asks", mark: "asking" } as const

export function AskMark() {
  return (
    <span aria-hidden className="grid size-4 shrink-0 place-items-center">
      <ThreadMark listed={ASKS} className="size-3.5" />
    </span>
  )
}
