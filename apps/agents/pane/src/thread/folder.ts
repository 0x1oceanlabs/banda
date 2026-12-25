/**
 * The folder a Thread works in, whole, as its Harness was started in it:
 * its Copy's, for one in a Copy (ADR 0145), else its Project's, as the
 * engine keeps them and not with their links followed. Its Harness names
 * the files it changed by their whole paths under it, and the Thread
 * names them from here (#2368), as `@` names a file it is handed.
 */
import { type RefObject, useCallback, useLayoutEffect } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { useRead } from "@banda/ui/hooks/use-read"
import { fromFolder, isWhole } from "@banda/ui/lib/paths"
import type { Chip } from "@banda/ui/module"
import type { PaneProps } from "@banda/ui/pane"
import type { ComposerHandle } from "../composer/Composer"
import { type Comment, isComment } from "../composer/comments"

/** `path` whole: as it is, or from `folder` (none while it is not
 * known). */
export function wholeIn(
  folder: string | undefined,
  path: string | null
): string | null {
  if (path === null) return null
  if (isWhole(path)) return path
  if (!folder) return null
  return `${folder.replace(/[\\/]+$/, "")}/${path.replace(/^\.\//, "")}`
}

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

/** Files an App attaches, and Files' rows dropped here, are named from
 * the Thread's folder (ADR 0073, decision 14). A comment on lines waits
 * above the text (ADR 0034, decision 9). Only a Pane with a composer
 * registers to receive them, so a closed Task never consumes them. */
export function useAttachments(
  composerRef: RefObject<ComposerHandle | null>,
  folder: string | undefined,
  register: PaneProps<unknown>["composer"],
  project: ProjectId
) {
  const take = useCallback(
    (chips: readonly Chip[]) => {
      const field = composerRef.current
      if (!field) return
      const commented: Comment[] = []
      for (const chip of chips) {
        const path = fromFolder(chip.path, folder)
        if (!isComment(chip)) field.point(path)
        else commented.push({ ...chip, path, id: crypto.randomUUID() })
      }
      if (commented.length > 0) field.comment(commented)
    },
    [composerRef, folder]
  )
  useLayoutEffect(() => {
    if (!register) return
    register(take, project)
    return () => register(null)
  }, [register, take, project])
  return take
}
