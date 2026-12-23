/**
 * The update widget's timings (ADR 0072, ADR 0131); Update.tsx uses
 * them.
 */

/** How long a download runs before the bar shows it: a Dev that differs
 * by a few blocks is down sooner, and the bar would only flicker. */
export const SHOW_AFTER = 2000

/** How long a Banda that restarted into a new version says so on its own
 * (ADR 0072, decision 4). */
export const UPDATED_FOR = 6000

/** How long the button that stops the Agents takes no click once it
 * comes, where Update was. */
export const STOPS_AFTER = 1000
