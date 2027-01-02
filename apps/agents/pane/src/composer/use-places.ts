/** Where a new Task may start, as the machines say it now. */
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { useMachineOf, useMachines } from "@banda/core/react"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { useMachine, useSeenNamed } from "@banda/ui/hooks/use-status"
import { openProjects, shownProjects } from "@banda/ui/lib/projects"
import { useMemo } from "react"
import { type Group, groupsOf, THIS_MACHINE } from "./where"

/** Where one that would start in `project`, on `host` through `engine`, may
 * start: the machines with their Projects, and what each is called. */
export function usePlaces(
  engine: Engine,
  project: ProjectId,
  host: string | undefined
) {
  const projects = useShownProjects(engine)
  const said = useMachine(engine)
  const seen = useSeenNamed(host)
  const machines = useMachines()
  // This machine's own name: the Window's of where its No Project is.
  const itself = machines?.find((one) => one.host === undefined)?.machine
  const here =
    useMachineOf(itself ?? project, undefined)?.shown?.named ?? THIS_MACHINE
  return useMemo(() => {
    const own = { host, away: false, machine: said, projects }
    const groups = groupsOf(machines, own)
    // Its own machine's part: while that machine is away, as the Window
    // kept it, so a Pane opened there meanwhile still says where it is.
    const mine = groups.find((group) => group.host === host)
    return {
      groups,
      mine,
      /** Its machine's No Project, once that machine said it. */
      machine: said ?? mine?.machine,
      projectOf: (id: ProjectId) =>
        projects.find((one) => one.id === id) ??
        mine?.projects.find((one) => one.id === id),
      nameOf: (group: Group) =>
        group.host === undefined
          ? here
          : (group.named ??
            (group.host === host ? seen : undefined) ?? {
              name: group.host,
              icon: THIS_MACHINE.icon,
            }),
    }
  }, [machines, host, said, projects, seen, here])
}

function useShownProjects(engine: Engine): ProjectSummary[] {
  const { listed } = useProjects(engine)
  // As the window lists them: pinned first, archived ones not at all;
  // nor one whose folder is missing, where no Thread starts.
  return useMemo(
    () =>
      listed.state === "ready"
        ? openProjects(shownProjects(listed.value))
        : NONE,
    [listed]
  )
}

const NONE: ProjectSummary[] = []
