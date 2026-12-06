/**
 * The folder a Thread works in, whole, as its Harness was started in it:
 * its Copy's, for one in a Copy (ADR 0145), else its Project's, as the
 * engine keeps them and not with their links followed. Its Harness names
 * the files it changed by their whole paths under it, and the Thread
 * names them from here (#2368), as `@` names a file it is handed.
 */
import { useCallback } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { useRead } from "@banda/ui/hooks/use-read"

export function useWorkFolder(
  engine: Engine,
  project: ProjectId,
  copy: string | undefined
): string | undefined {
  // The Project's, as its machine says it now (ADR 0127).
  const { listed } = useProjects(engine)
  const copied = useRead(
    useCallback(
      async () =>
        copy === undefined
          ? undefined
          : (await engine.call("projects.copies", { project })).find(
              (one) => one.name === copy
            )?.folder,
      [engine, project, copy]
    )
  )
  if (copy !== undefined)
    return copied.state === "ready" ? copied.value : undefined
  return listed.state === "ready"
    ? listed.value.find((one) => one.id === project)?.folder
    : undefined
}
