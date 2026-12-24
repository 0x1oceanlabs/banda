/**
 * What a card offers under the pointer (ADR 0098, decision 10), by where
 * its Thread stands: Later first, then Archive; Wake in Later; Unarchive
 * in the Archive. Pure, so plain tests cover it.
 */
import type { Listed } from "@banda/ui/pane"
import { may, mayChange, type Stand } from "@banda/ui/status"

/** An act a card offers, by its id. */
export type Act = "later" | "archive" | "wake" | "unarchive"

const LATER: readonly Act[] = ["later"]
const LATER_ARCHIVE: readonly Act[] = ["later", "archive"]
const WAKE: readonly Act[] = ["wake"]
const UNARCHIVE: readonly Act[] = ["unarchive"]

/**
 * The acts of a card whose Thread, `listed`, stands at `stand`, in their
 * order:
 * - one that asks: Later, as it is never archived while it asks (decision
 *   11), a Woke one asking again too;
 * - Done, Failed, Woke and Open: Later, Archive;
 * - at work: Later, whose picker offers "When it's done" first;
 * - put off: Wake; archived: Unarchive;
 * - none where its Person only reads it.
 */
export function actsOf(
  stand: Stand,
  listed: Pick<Listed, "can" | "manages" | "mark" | "arc" | "archived">
): readonly Act[] {
  // Only Reopen in the Thread, even when a held message still calls.
  if (listed.archived === "closed" || !mayChange(listed)) return []
  switch (stand) {
    case "later":
      return WAKE
    case "archived":
      return UNARCHIVE
    case "working":
      return LATER
    default:
      return may(listed, "archive") ? LATER_ARCHIVE : LATER
  }
}
