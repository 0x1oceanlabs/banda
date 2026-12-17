/**
 * The folder a Files Pane opens on, which its args name `""`: its
 * Project's, or that of the Copy it was opened in. Its args take its whole
 * path once it is read. Where it is not there the Pane says so, and it is
 * read again as the Project is missing no more (#3969).
 */
import { useEffect, useMemo, useRef } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import type { useProjects } from "@banda/ui/hooks/use-projects"
import { useRead } from "@banda/ui/hooks/use-read"
import type { TreeArgs } from "./TreePane"
import { within } from "./where"

/** Where it is; why it is not read, where the engine said so; or none of
 * them while it is not known. */
export type TopFolder = {
  path: string | null
  unread?: { gone: boolean; note?: string }
}

export function useTop(
  engine: Engine,
  project: ProjectId,
  args: TreeArgs,
  update: (args: TreeArgs) => void,
  projects: ReturnType<typeof useProjects>["listed"]
): TopFolder {
  const { copy, dir } = args
  const own =
    projects.state === "ready"
      ? projects.value.find((one) => one.id === project)
      : undefined
  const missing = own?.missing === true
  // The engine names it, a Copy's when the call is in that Copy.
  const read = useMemo(() => {
    // Read again as the Project goes missing, and as it is found.
    void missing
    const at = copy ? engine.in(copy) : engine
    return () => at.call("files.stat", { paths: [""] }, { project })
  }, [engine, project, copy, missing])
  const top = useRead(read)
  const path = top.state === "ready" ? (top.value[0]?.path ?? null) : null
  const known = top.state !== "loading" && projects.state !== "loading"

  // `""` is named once it is read.
  useEffect(() => {
    if (dir === "" && path) update({ ...args, dir: path })
  }, [args, dir, path, update])

  // A Copy that is gone has no folder: the Pane shows the Project's, and
  // says so. While that is missing too, it waits for it, its Copy kept.
  const gone = copy !== undefined && dir === "" && known && !path && !missing
  useEffect(() => {
    if (!gone) return
    toast.warning("This Task's copy is gone. Files shows the Project's folder.")
    const rest = { ...args }
    delete rest.copy
    update(rest)
  }, [gone, args, update])

  // Found, or located elsewhere: a Pane in the folder that was missing
  // goes to the Project's as it is now.
  const was = useRef<string>(undefined)
  useEffect(() => {
    if (missing) was.current = own?.folder
    else if (own && was.current !== undefined) {
      const old = was.current
      was.current = undefined
      if (dir !== "" && within(old, dir) !== null)
        update({ ...args, dir: "", open: [], selected: null })
    }
  }, [missing, own, dir, args, update])

  if (path || !known || gone) return { path }
  return {
    path,
    unread:
      top.state === "refused"
        ? {
            gone: top.refusal.code === "not_found",
            note: top.refusal.message,
          }
        : { gone: true },
  }
}
