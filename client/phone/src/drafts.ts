/**
 * What the Person wrote in a Task's message box and did not send (#4457):
 * kept by the Task in a file of the app's own, so it is there again after
 * the system ended the app behind, which it does with no word. A draft
 * only: the phone sends nothing later by itself (#3569).
 */
import type { Native } from "./link"

/** Before a phone could take another invitation, all its drafts
 * belonged to the one machine it had paired with. */
const ORIGINAL = "drafts.json"
const file = (owner: string) => `drafts-${owner}.json`
type Files = Pick<Native, "read" | "write">

/** Copy the old pairing's drafts before spending an invitation. Until
 * paired.json changes, the original is still the authoritative file,
 * including after a cancellation, a refusal or a failed write. */
export function separate(native: Files, owner: string) {
  const old = native.read(ORIGINAL)
  if (old) native.write(file(owner), old)
}

/** The most Tasks a draft is kept for: the oldest written goes first. */
export const MOST = 50
/** The longest draft kept, in characters: more is cut at its end. */
export const LONGEST = 20_000

/** The drafts, by the name of a Task's box (`boxOf`). */
export type Drafts = {
  of: (task: string) => string
  /** Keeps `text` for `task`, and none where it is empty. */
  keep: (task: string, text: string) => void
}

/** What the file holds, if it reads: the drafts, the oldest first. */
function read(native: Files, name: string): Map<string, string> {
  try {
    const held: unknown = JSON.parse(native.read(name) ?? "[]")
    if (!Array.isArray(held)) return new Map()
    return new Map(
      held.flatMap((one: unknown) =>
        Array.isArray(one) &&
        typeof one[0] === "string" &&
        typeof one[1] === "string"
          ? [[one[0], one[1]] as [string, string]]
          : []
      )
    )
  } catch {
    // A file that does not read holds no draft.
    return new Map()
  }
}

/** The drafts kept through `native`, read once and written at each
 * change. The bounds are the file's: what the app holds while it lives
 * is whole. */
export function drafts(native: Files, owner: string | undefined): Drafts {
  const name = owner === undefined ? ORIGINAL : file(owner)
  const kept = read(native, name)
  /** Whether the file is behind what is held: a write failed. */
  let stale = false
  const write = () => {
    const bounded = [...kept]
      .slice(-MOST)
      .map(([task, text]) => [task, text.slice(0, LONGEST)])
    try {
      native.write(name, JSON.stringify(bounded))
      stale = false
    } catch {
      // A phone that cannot write keeps the draft while the app lives,
      // and writes at the next one kept.
      stale = true
    }
  }
  return {
    of: (task) => kept.get(task) ?? "",
    keep: (task, text) => {
      const same = (kept.get(task) ?? "") === text
      // Kept again, a draft is the latest, the same text too: the oldest
      // go first where there are too many.
      kept.delete(task)
      if (text) kept.set(task, text)
      if (!same || stale) write()
    },
  }
}
