/**
 * Why an act leaves a card where it is (spec §2.6, "Refusals"): the
 * words of the toast `S` shows on a card that asks or works. Pure but
 * for the one toast.
 */
import { toast } from "@banda/ui/components/sonner"
import type { Listed } from "@banda/ui/pane"
import type { Stand } from "@banda/ui/status"

/** The toast a refusal shows in: one at a time. */
const REFUSED = "sidebar-refused"

/**
 * Why the sidebar's `S` leaves a card where it is (spec §2.6, "Refusals"):
 * one that asks is answered first, and one at work waits for its turn's
 * end; `later` names the key in force that puts it off. The toast's title
 * says what stops it, and its next line, which wraps, what to do. None for
 * any other card.
 */
export function refusalOf(
  { stand, listed }: { stand: Stand; listed: Pick<Listed, "title" | "mark"> },
  later: string | undefined
): { title: string; description: string } | undefined {
  const title = `“${listed.title}”`
  if (stand === "working")
    return {
      title: `${title} is at work.`,
      description: later
        ? `${later} puts it off until it's done.`
        : "Put it off until it's done.",
    }
  if (listed.mark === "asking")
    return {
      title: `${title} asks you.`,
      description: later
        ? `Answer it, or ${later} puts it off.`
        : "Answer it, or put it off.",
    }
  return undefined
}

/** Says why `S` leaves the card, by `refusalOf`, in a toast, never a
 * shake, and whether it said it. Where it has no words, as for a card
 * its engine says may not be archived (`can`, P1-11), its caller asks
 * that engine with no card moved, and it refuses in its own. */
export function refused(
  card: Parameters<typeof refusalOf>[0],
  later: string | undefined
): boolean {
  const why = refusalOf(card, later)
  if (why) toast(why.title, { id: REFUSED, description: why.description })
  return why !== undefined
}
