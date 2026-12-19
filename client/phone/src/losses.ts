/**
 * The app behind and in front (ADR 0202, decision 7; #4457): behind, the
 * phone has no link, and in front it dials at once. Which of the two the
 * app is comes from the system's word for its state.
 */

/**
 * Whether the app is behind, by the system's word for its state: in
 * front while `active`, behind in the `background`. Any other word
 * changes nothing: iOS says `inactive` as a call comes in or its
 * switcher opens over the app, which goes on being shown.
 */
export const behind = (state: string): boolean | undefined =>
  state === "active" ? false : state === "background" ? true : undefined

/** Why a socket asked of a paused link closes, in the link's words. */
export const PAUSED = "the app is not in front"

/** How long the link waits, as the app goes behind, for the word of what
 * is on its way: the system gives an app a few seconds there. */
export const LINGERS = 2_000

/** What the boxes told the page and have no word of yet. */
const going = new Set<Promise<unknown>>()

/** `went` is on its way until it settles. */
export function goes(went: Promise<unknown>) {
  going.add(went)
  const over = () => void going.delete(went)
  went.then(over, over)
}

/** Settles once nothing is on its way, or after `LINGERS`: a send the
 * Person made as they left has its word before the link closes under
 * it. */
export const settled = (): Promise<void> =>
  going.size === 0
    ? Promise.resolve()
    : new Promise((resolve) => {
        const late = setTimeout(resolve, LINGERS)
        void Promise.allSettled([...going]).then(() => {
          clearTimeout(late)
          resolve()
        })
      })
