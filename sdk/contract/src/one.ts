/**
 * The route of the page's one-Pane entry (ADR 0202, decision 2; #4283):
 * written once, for the page that reads it and the phone's app that
 * writes it.
 */
import type { ProjectId } from "./generated/ProjectId"

/** A Project's ID as the engine makes them, and a Pane's kind, as the
 * route takes them: the phone's bridge reads them so too. */
const PROJECT = String.raw`[\w-]{1,64}`
const KIND = String.raw`[\w.-]{1,64}`
const ROUTE = new RegExp(
  String.raw`^#one\/(${PROJECT})\/(${KIND})\/([^/]{1,256})(?:(/writes)(?:~[1-9]\d{0,14})?(?:/(${KIND})/([^/]{1,256}))?)?$`
)

/** Whether `value` reads as a Project's ID in the route. */
export const isProject = (value: unknown): value is string =>
  typeof value === "string" && new RegExp(`^${PROJECT}$`).test(value)

/** Whether `value` reads as a Pane's kind in the route. */
export const isKind = (value: unknown): value is string =>
  typeof value === "string" && new RegExp(`^${KIND}$`).test(value)

/** What the one-Pane entry shows: a thing that is there, by its kind and
 * its ID, of `project`, and whether the place writes the messages. */
export type Shown = {
  project: ProjectId
  kind: string
  shows: string
  writes?: true
  /** The place selected a tab over this Pane. Both belong to the same
   * Project. Its own box writes to the selected tab alone (#5039). */
  tab?: { kind: string; shows: string }
}

/** What a route shows in place of an ID for a new one, where its place
 * writes the messages (`/writes`): the kind's new Pane, as its menu
 * opens it, made by the Person's first send there and never by the link
 * (#4452). Once made, the page says it opens the Pane of what was made,
 * and the place moves to its route. */
export const NEW = "new"

/** The page's route that shows `shown` as the only Pane of a place with
 * no window around it (ADR 0202, decision 2): the phone's frame names its
 * Pane so, a Task's Thread with no composer. A visit number distinguishes
 * the writing box after Back. It belongs to the route alone. `oneOf`
 * still names the same Pane, so its form stays mounted (#5039). */
export function oneRoute(
  { project, kind, shows, writes, tab }: Shown,
  visit = 0
): string {
  const root = `#one/${project}/${kind}/${encodeURIComponent(shows)}`
  if (!writes) return root
  const over = tab ? `/${tab.kind}/${encodeURIComponent(tab.shows)}` : ""
  const again = visit && shows !== NEW ? `~${visit}` : ""
  return `${root}/writes${again}${over}`
}

/** What the page at `hash` shows alone, if it is such a place's: a
 * Project's ID as the engine makes them, a kind, the ID of what it shows,
 * and `/writes` where the place writes the messages. Nothing else of a
 * Pane comes from the link: its kind makes its args (`PaneKind.named`). */
export function oneOf(hash: string): Shown | undefined {
  const [, project, kind, said, writes, over, id] = ROUTE.exec(hash) ?? []
  if (!project || !kind || !said) return undefined
  try {
    const shows = decodeURIComponent(said)
    const tab =
      over && id ? { kind: over, shows: decodeURIComponent(id) } : undefined
    // A tab names an existing Pane. The place starts a new one only
    // with an explicit send under the primary route.
    if (tab && (shows === NEW || tab.shows === NEW)) return undefined
    return {
      project: project as ProjectId,
      kind,
      shows,
      ...(writes && { writes: true }),
      ...(tab && { tab }),
    }
  } catch {
    return undefined
  }
}
