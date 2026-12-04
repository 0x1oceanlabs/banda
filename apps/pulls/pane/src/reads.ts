/**
 * The pull requests the window read of late, by Project and page: a
 * card under the pointer shows a read up to a minute old, and the Pane,
 * which always reads anew, leaves its read here for the card.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Page } from "@banda/contract/pulls"
import { MINUTE } from "@banda/ui/lib/words"

type Kept = { at: number; reading: Promise<Page>; page?: Page }
const reads = new Map<string, Kept>()

const keyOf = (project: ProjectId, pull: string) => `${project} ${pull}`

/** The page read within `fresh` ms, if one is here already. */
export function keptPull(
  project: ProjectId,
  pull: string,
  fresh = MINUTE
): Page | undefined {
  const kept = reads.get(keyOf(project, pull))
  return kept && Date.now() - kept.at < fresh ? kept.page : undefined
}

/** A pull request's page: the read of the last `fresh` ms, or a new one. */
export function readPull(
  engine: Engine,
  project: ProjectId,
  pull: string,
  fresh = MINUTE
): Promise<Page> {
  const now = Date.now()
  // What no card would show any more goes, so the list stays short.
  for (const [key, kept] of reads)
    if (now - kept.at >= MINUTE) reads.delete(key)
  const key = keyOf(project, pull)
  const kept = reads.get(key)
  if (kept && now - kept.at < fresh) return kept.reading
  const reading = engine.call(
    "pulls.page",
    { pull },
    { project }
  ) as Promise<Page>
  const mine: Kept = { at: now, reading }
  reads.set(key, mine)
  reading.then(
    (page) => {
      mine.page = page
    },
    // A read that failed is not kept: the next one asks again.
    () => reads.get(key) === mine && reads.delete(key)
  )
  return reading
}

/** Forgets every read: for a test. */
export const forgetPulls = () => reads.clear()
