/**
 * The sections of the sidebar's list, by name: the key of each and whether
 * it is folded, which the list's view keeps.
 */

/** The sections of the list with every place in it, in their order (ADR
 * 0188): the Arcs' folder, in it the Arcs of other members (#5370), what
 * the Person pinned, the Inbox's parts, the open Panes that are no
 * Task's, then Later and the Archive. The first two and the last two
 * first show folded. */
export type Section =
  | "arcs"
  | "others"
  | "pinned"
  | "turn"
  | "open"
  | "working"
  | "panes"
  | "later"
  | "archive"
const SHUT: ReadonlySet<Section> = new Set([
  "arcs",
  "others",
  "later",
  "archive",
])

/** A section's key, its head's and its fold's. */
export const sectionKey = (section: Section): string => `section:${section}`

/** Whether `section` is folded, by what the Person `turned` from how it
 * first shows. */
export const sectionFolded = (
  section: Section,
  turned?: ReadonlySet<string>
): boolean => (turned?.has(sectionKey(section)) ?? false) !== SHUT.has(section)
