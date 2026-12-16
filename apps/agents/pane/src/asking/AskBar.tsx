/**
 * The line over the composer while Questions wait in the chat (ADR 0199,
 * #3805): how many, and the first of them. It opens to a row for each,
 * and a row goes to its Question. It answers none.
 */
import { useState } from "react"
import { Satellite } from "@banda/ui/components/satellite"
import { useNow } from "@banda/ui/hooks/use-now"
import { cn } from "@banda/ui/lib/utils"
import { short } from "@banda/ui/lib/words"
import { ChevronDownIcon } from "lucide-react"

/** A Question that waits, as the line says it. */
export type Waits = {
  id: string
  /** Who asks, "Claude" or a sub-agent's label; none for an App, whose
   * words say it. */
  who?: string
  /** A sub-agent asks, or a Crew's agent. */
  other: boolean
  words: string
  at: number
}

const MINUTE = 60_000

export function AskBar({
  waits,
  onGo,
}: {
  /** The Questions that wait, the first asked first; at least one. */
  waits: readonly Waits[]
  onGo: (id: string) => void
}) {
  const [open, setOpen] = useState(false)
  const now = useNow(MINUTE, open)
  const [first] = waits
  return (
    <div
      role="group"
      aria-label="Questions that wait"
      className="flex shrink-0 flex-col overflow-hidden rounded-card border [border-color:color-mix(in_srgb,var(--attention)_35%,var(--border))] bg-block text-meta"
    >
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex h-8 w-full shrink-0 items-center gap-2.5 rounded-card pr-2.5 pl-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
      >
        <span className="flex shrink-0 items-center gap-1.5 font-semibold text-attention">
          <Dot />
          {waits.length === 1
            ? "1 question waits"
            : `${waits.length} questions wait`}
        </span>
        <span className="min-w-0 flex-1 truncate text-muted-foreground">
          {!open && (first.who ? `${first.who}: ${first.words}` : first.words)}
        </span>
        <ChevronDownIcon
          aria-hidden
          className={cn(
            "size-3.5 shrink-0 text-muted-foreground transition-transform duration-(--dur-fast) motion-reduce:transition-none",
            open && "rotate-180"
          )}
        />
      </button>
      {open && (
        <ul className="max-h-48 overflow-y-auto px-1 pb-1">
          {waits.map(({ id, who, other, words, at }) => (
            <li key={id}>
              <button
                type="button"
                onClick={() => onGo(id)}
                className="flex h-7.5 w-full items-center gap-2 rounded-control px-2.5 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
              >
                {other ? <Satellite state="asks" size={10} /> : <Dot />}
                {who && (
                  <span className="max-w-32 shrink-0 truncate text-muted-foreground">
                    {who}
                  </span>
                )}
                <span className="min-w-0 flex-1 truncate">{words}</span>
                <span className="shrink-0 text-muted-foreground tabular-nums">
                  {short(at, now)}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}

/** What waits for the Person, as a dot. */
function Dot() {
  return (
    <span aria-hidden className="size-1.5 shrink-0 rounded-full bg-attention" />
  )
}
