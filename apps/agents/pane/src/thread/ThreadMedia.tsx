import { useCallback, useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import {
  MarkdownMedia,
  type ShowPicture,
  showFile,
} from "@banda/ui/components/markdown-media"
import { useFileMint } from "@banda/ui/hooks/use-file-url"
import { useProjects } from "@banda/ui/hooks/use-projects"
import type { PaneProps } from "@banda/ui/pane"
import { ImageLook, lookThrough } from "../image/look"
import { TableLook, tablesThrough } from "../table/look"

/** Resolves the media paths in this Thread's replies on `engine`, the
 * Pane's session: the machine that has its Project gives a token for a
 * picture, a video or a sound alone (`bytes.issue`, `media`), which the
 * desktop relays to it (ADR 0106, step 4c). Asked again as that engine
 * restarts. Its images are looked at whole as `run` asks (ADR 0193): a
 * reply's local picture as a file, in Quick Look or a Pane, and an image
 * that is no file through `agents.image.show`; a reply's table through
 * `agents.table.show`. */
export function ThreadMedia({
  engine,
  project,
  run,
  children,
}: {
  engine: Engine
  project: ProjectId
  run: PaneProps<never>["run"]
  children: React.ReactNode
}) {
  const mint = useFileMint(engine, project, "media")
  const resolve = useCallback(
    (path: string) => {
      const whole = decoded(path)
      if (!mint || whole === null) return Promise.resolve(null)
      return mint(whole)
    },
    [mint]
  )
  // `show.file@1` takes a whole path: one from the Project's folder is
  // made whole there, as the engine reads it to draw it (`bytes.issue`).
  const { listed } = useProjects(engine)
  const folder =
    listed.state === "ready"
      ? listed.value.find((one) => one.id === project)?.folder
      : undefined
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

/** `path` whole: as it is, or from `folder` (none while it is not
 * known). */
function wholeIn(
  folder: string | undefined,
  path: string | null
): string | null {
  if (path === null) return null
  if (path.startsWith("/") || /^[A-Za-z]:[\\/]/.test(path)) return path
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
