/**
 * Where a Project's folder is, as a Pane follows it: what the Pane shows of
 * it is read again as the folder goes missing, is located or moves (#3969,
 * #5466).
 */
import { useState } from "react"
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { useProjects } from "@banda/ui/hooks/use-projects"

/** The Project, once `projects` are listed, and how many times its folder
 * went or came to another place since. */
export function usePlace(
  projects: ReturnType<typeof useProjects>["listed"],
  project: ProjectId
): { own: ProjectSummary | undefined; moves: number } {
  const own =
    projects.state === "ready"
      ? projects.value.find((one) => one.id === project)
      : undefined
  const place = own && `${own.missing}\0${own.folder}`
  const [seen, setSeen] = useState({ place, moves: 0 })
  // The first listed is where it was read already.
  if (place !== undefined && place !== seen.place)
    setSeen({
      place,
      moves: seen.moves + (seen.place === undefined ? 0 : 1),
    })
  return { own, moves: seen.moves }
}
