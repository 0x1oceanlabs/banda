import { useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import {
  MarkdownMedia,
  type ShowPicture,
  showFile,
} from "@banda/ui/components/markdown-media"
import { type Mint, useFileMint } from "@banda/ui/hooks/use-file-url"
import { isWhole } from "@banda/ui/lib/paths"
import type { PaneProps } from "@banda/ui/pane"
import { ImageLook, lookThrough } from "../image/look"
import { TableLook, tablesThrough } from "../table/look"
import { useWorkFolder } from "./folder"

/** Resolves the media paths in this Thread's replies on `engine`, the
 * Pane's session, in `copy`, the Copy its Task works in, if any
 * (`mediaMint`): the machine that has its Project gives a token for a
 * picture, a video or a sound alone (`bytes.issue`, `media`), which the
 * desktop relays to it (ADR 0106, step 4c). Asked again as that engine
 * restarts. Its images are looked at whole as `run` asks (ADR 0193): a
 * reply's local picture as a file, in Quick Look or a Pane, and an image
 * that is no file through `agents.image.show`; a reply's table through
 * `agents.table.show`. */
export function ThreadMedia({
  engine,
  project,
  copy,
  run,
  children,
}: {
  engine: Engine
  project: ProjectId
  copy: string | undefined
  run: PaneProps<never>["run"]
  children: React.ReactNode
}) {
  const there = useFileMint(engine.in(copy), project, "media")
  const inProject = useFileMint(engine, project, "media")
  const resolve = useMemo(
    () => mediaMint(there, copy === undefined ? null : inProject),
    [there, inProject, copy]
  )
  // `show.file@1` takes a whole path: one from the folder its Task works
  // in is made whole there, as the engine reads it to draw it
  // (`bytes.issue`).
  const folder = useWorkFolder(engine, project, copy)
  const show = useMemo<ShowPicture | undefined>(
    () =>
      run &&
      ((path) => {
        const file = wholeIn(folder, decoded(path))
        return file ? showFile(run, project, file, true) : null
      }),
    [run, project, folder]
  )
  const image = useMemo(() => lookThrough(run, project), [run, project])
  const table = useMemo(() => tablesThrough(run, project), [run, project])
  return (
    <MarkdownMedia resolve={resolve} show={show}>
      <ImageLook look={image}>
        <TableLook look={table}>{children}</TableLook>
      </ImageLook>
    </MarkdownMedia>
  )
}

/** How a path a reply wrote is asked for: `there`, where its Task works,
 * and one written whole also `inProject`, where its Copy refuses it or is
 * gone; none there for a Task in no Copy. */
export function mediaMint(there: Mint | null, inProject: Mint | null): Mint {
  return async (path) => {
    const file = decoded(path)
    if (!there || file === null) return null
    const url = await there(file)
    return url === null && inProject && isWhole(file) ? inProject(file) : url
  }
}

/** `path` whole: as it is, or from `folder` (none while it is not
 * known). */
function wholeIn(
  folder: string | undefined,
  path: string | null
): string | null {
  if (path === null) return null
  if (isWhole(path)) return path
  if (!folder) return null
  return `${folder.replace(/[\\/]+$/, "")}/${path.replace(/^\.\//, "")}`
}

/** A path as markdown wrote it, which escapes spaces and Unicode in
 * destinations once; none when it cannot be read. */
function decoded(path: string): string | null {
  try {
    return decodeURIComponent(path)
  } catch {
    return null
  }
}
