/**
 * The folder a Files Pane opens on, which its args name `""`: its
 * Project's, or that of the Copy it was opened in. Its args take its whole
 * path once it is read, and another as the folder moves. Where it is not
 * there the Pane says so, and it is read again as the Project is missing
 * no more (#3969).
 */
import { useEffect, useMemo, useRef } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import type { useProjects } from "@banda/ui/hooks/use-projects"
import { useRead } from "@banda/ui/hooks/use-read"
import { usePlace } from "./place"
import { movedTo } from "./read"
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
  const { own, moves } = usePlace(projects, project)
  const missing = own?.missing === true
  // The engine names it, a Copy's when the call is in that Copy.
  const read = useMemo(() => {
    void moves
    const at = copy ? engine.in(copy) : engine
    return () => at.call("files.stat", { paths: [""] }, { project })
  }, [engine, project, copy, moves])
  const top = useRead(read)
  const path = top.state === "ready" ? (top.value[0]?.path ?? null) : null
  const known = top.state !== "loading" && projects.state !== "loading"

  // `""` is named once it is read.
  useEffect(() => {
    if (dir === "" && path) update({ ...args, dir: path })
  }, [args, dir, path, update])

  // A folder the Project had before it moved, or one in it: the Pane goes
  // to where that is now, as it is (#5466). One in the folder that was
  // missing, and is found or located, goes to the Project's as it is now
  // where the engine knows no other.
  const outside = !copy && dir !== "" && path && within(path, dir) === null
  const asked = useRead(
    useMemo(
      () =>
        outside ? () => movedTo(engine, project, [dir], undefined, true) : null,
      [engine, project, outside, dir]
    )
  )
  const was = useRef<string>(undefined)
  useEffect(() => {
    if (missing) was.current = own?.folder
    if (missing || !path || (outside && asked.state === "loading")) return
    const old = was.current
    was.current = undefined
    const now = asked.state === "ready" ? asked.value.get(dir) : undefined
    if (now) update({ ...args, dir: now })
    else if (old !== undefined && dir !== "" && within(old, dir) !== null)
      update({ ...args, dir: "", open: [], selected: null })
  }, [missing, own, path, outside, asked, dir, args, update])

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
