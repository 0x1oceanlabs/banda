import type { ProjectId } from "@banda/contract"

/** What the one-Pane entry shows: a thing that is there, by its kind and
 * its ID, of `project`, and whether the place writes the messages. */
export type Shown = {
  project: ProjectId
  kind: string
  shows: string
  writes?: true
}

/** The page's route that shows `shown` as the only Pane of a place with
 * no window around it (ADR 0202, decision 2): the phone's frame names its
 * Pane so, a Task's Thread with no composer ending in `/writes`. */
export const oneRoute = ({ project, kind, shows, writes }: Shown) =>
  `#one/${project}/${kind}/${encodeURIComponent(shows)}${writes ? "/writes" : ""}`

/** What the page at `hash` shows alone, if it is such a place's: a
 * Project's ID as the engine makes them, a kind, the ID of what it shows,
 * and `/writes` where the place writes the messages. Nothing else of a
 * Pane comes from the link: its kind makes its args (`PaneKind.named`). */
export function oneOf(hash: string): Shown | undefined {
  const [, project, kind, said, writes] =
    /^#one\/([\w-]{1,64})\/([\w.-]{1,64})\/([^/]{1,256})(\/writes)?$/.exec(
      hash
    ) ?? []
  if (!project || !kind || !said) return undefined
  try {
    return {
      project: project as ProjectId,
      kind,
      shows: decodeURIComponent(said),
      ...(writes && { writes: true }),
    }
  } catch {
    return undefined
  }
}
