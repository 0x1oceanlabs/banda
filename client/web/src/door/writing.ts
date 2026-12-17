/**
 * Whether anything is being written on the page now, that loading it
 * again would lose or break off (#3928): what decides whether an old page
 * loads itself again. It looks from the page's start, as what was typed
 * before the machine was updated counts too.
 */
import { isHeld } from "@banda/ui/hooks/use-hold"
import type { Label } from "@banda/ui/pane"

/** How long after the Person's last key, press or paste the page counts
 * as in use. Dictation from outside the page types only once it ends, and
 * before that the page has seen no more than the key that began it. */
export const IN_USE = 60_000

/** What the Person does on the page that says they are using it. */
const TOUCHES = ["keydown", "pointerdown", "wheel", "paste", "input"]

/** Inputs that hold no words: what is ticked or picked there acts at
 * once, or its form holds the page (`useHold`). */
const NO_WORDS = new Set(["checkbox", "radio", "range", "color", "button"])

/** Where what is typed is kept as it is typed, as a file's editor does
 * (`use-hold.ts`). */
const SAVES = "[data-saves]"

/** The words field `at` holds. */
const wordsIn = (at: Element): string => {
  if (at instanceof HTMLTextAreaElement) return at.value
  if (at instanceof HTMLInputElement)
    return NO_WORDS.has(at.type) ? "" : at.value
  return at.textContent
}

/** Whether field `at` still holds what the Person wrote, who left `left`
 * in it where it is a line. A line that shows another by now was taken, as an address once
 * the page went there; a longer text may change under them, as a name
 * picked for an `@` does, and is theirs while there is any. */
function stands(at: Element, left: string): boolean {
  const words = wordsIn(at)
  if (at instanceof HTMLInputElement && words !== left) return false
  return words.trim() !== ""
}

/** Looks at what is typed on `page`, and says whether anything is being
 * written there now. `labels` are what its Panes say they show. */
export function writingOn(
  page: Document,
  labels: () => ReadonlyMap<string, Label | null>,
  now: () => number = Date.now
): () => boolean {
  /** Each field typed in; a line's with the words the Person left there.
   * A longer text is not read at each key. */
  const typed = new Map<Element, string>()
  /** Where a word is half composed. */
  let composing: Element | undefined
  let last = -Infinity
  const on = (event: string, hear: (event: Event) => void) =>
    page.addEventListener(event, hear, { capture: true, passive: true })
  for (const touch of TOUCHES) on(touch, () => void (last = now()))
  on("input", ({ target }) => {
    if (target instanceof Element && !target.closest(SAVES))
      typed.set(target, target instanceof HTMLInputElement ? target.value : "")
  })
  // An input method or a phone's dictation, in the middle of a word.
  on("compositionstart", ({ target }) => {
    if (target instanceof Element) composing = target
  })
  on("compositionend", () => void (composing = undefined))

  return () => {
    for (const [field, left] of typed)
      if (!field.isConnected || !stands(field, left)) typed.delete(field)
    return (
      // A field taken away in the middle of a word hears no end of it.
      composing?.isConnected === true ||
      now() - last < IN_USE ||
      isHeld() ||
      typed.size > 0 ||
      [...labels().values()].some((label) => label?.edits === "unsaved")
    )
  }
}
