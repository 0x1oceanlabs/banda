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

/** The most Tasks a draft is kept for: the oldest written goes first. */
export const MOST = 50
/** The longest draft kept, in characters: more is cut at its end. */
export const LONGEST = 20_000

/** The drafts, by the name of a Task's box (`boxOf`). */
export type Drafts = {
  of: (task: string) => string
  /** Keeps `text` for `task`, and none where it is empty. */
  keep: (task: string, text: string) => void
  /** Before replacing the pairing. Throws if any draft would be lost. */
  save: () => void
  /** After the new pairing has been saved. The same owner keeps even
   * the drafts that did not fit in the file. */
  afterPair: (next: string) => Drafts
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
export function drafts(native: Files, owner: string, legacy = false): Drafts {
  let name = legacy ? ORIGINAL : file(owner)
  const kept = read(native, name)
  let copied = false
  /** Whether the file is behind what is held: a write failed. */
  let stale = false
  const write = () => {
    const bounded = [...kept]
      .slice(-MOST)
      .map(([task, text]) => [task, text.slice(0, LONGEST)])
    native.write(name, JSON.stringify(bounded))
    copied = false
    stale = false
  }
  const current: Drafts = {
    of: (task) => kept.get(task) ?? "",
    keep: (task, text) => {
      const same = (kept.get(task) ?? "") === text
      // Kept again, a draft is the latest, the same text too: the oldest
      // go first where there are too many.
      kept.delete(task)
      if (text) kept.set(task, text)
      if (same && !stale) return
      try {
        write()
      } catch {
        // Keep the text in memory and retry with the next change.
        stale = true
      }
    },
    save: () => {
      if (stale) write()
      // Until paired.json changes the original remains authoritative,
      // even if an invitation is refused or cancelled.
      if (name === ORIGINAL && !copied) {
        const old = native.read(ORIGINAL)
        if (old) native.write(file(owner), old)
        copied = true
      }
    },
    afterPair: (next) => {
      // The old file is no longer authoritative, even for a late reply
      // to a message that was on its way when the box closed.
      name = file(owner)
      return next === owner ? current : drafts(native, next)
    },
  }
  return current
}
