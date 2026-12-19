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
