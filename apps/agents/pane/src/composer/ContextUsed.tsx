import { RingMeter } from "@banda/ui/components/ring-meter"
import type { Usage } from "@banda/contract/agents"
import { contextWords, costWords, shareOf } from "./usage"

/** From this share of its context used, how full it is shows. */
const HALF_FULL = 50

/** From this share of its context used, an Agent is near the point where
 * its Harness compacts or stops: the share shows as a warning. */
const NEARLY_FULL = 80

/** How full the Agent's context is, from half full: a ring, and the
 * share, which gives way in a narrow Task as the foot's words do (#4538)
 * while the ring stays; what it cost so far on hover, when the Harness
 * says. */
export function ContextUsed({ usage }: { usage: Usage }) {
  const share = shareOf(usage)
  if (share < HALF_FULL) return null
  const { cost } = usage
  const words =
    contextWords(usage) + (cost ? `. ${costWords(cost)} so far.` : ".")
  return (
    <span
      title={words}
      data-full={share >= NEARLY_FULL || undefined}
      className="flex h-7 shrink-0 items-center gap-1.5 px-1.5 text-meta text-muted-foreground tabular-nums in-data-[slot=composer-under]:h-6 data-full:text-destructive"
    >
      <RingMeter
        className="size-3.5"
        value={share}
        aria-label="Context used"
        getAriaValueText={() => words}
      />
      <span className="hidden @min-[18rem]/thread:inline">{share}%</span>
    </span>
  )
}
