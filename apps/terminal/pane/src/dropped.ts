/**
 * Files dropped on a terminal (#1833, step 5) type their paths, quoted
 * for a shell, as a paste: Files' rows of its machine, and another app's
 * files when the terminal runs on this computer.
 */
import type { ProjectId } from "@banda/contract"
import type { ProjectFile } from "@banda/core/react"
import type { PaneProps } from "@banda/ui/pane"
import { droppedFiles } from "@banda/ui/lib/file-drag"

/** What a drop on a terminal types: the paths, or why it types none. */
export type Dropped = { paths: readonly string[] } | { why: string }

/** Why another app's file goes to no terminal of another machine. */
export const NOT_HERE =
  "A file from another app goes only to a terminal on this computer"

/** Why a dropped file that is on no disk, as an image from a web page,
 * or any in a browser, types nothing. */
export const NO_PATH = "That file has no path on this computer"

/**
 * What a drop of `data` on a terminal of `project` types: Files' rows of
 * the terminal's machine by their paths there, another app's files by
 * their paths on this computer while the terminal runs here; none for a
 * drop with no file.
 */
export function droppedOn(
  data: DataTransfer,
  project: ProjectId,
  { device, file }: Pick<PaneProps<unknown>, "device" | "file">
): Dropped | null {
  const ours = droppedFiles(data)
  if (ours) return ofFiles(ours, project, device)
  if (data.files.length === 0) return null
  const paths: string[] = []
  for (const one of data.files) {
    const path = device?.pathOf(one)
    if (path === undefined) return { why: NO_PATH }
    paths.push(path)
  }
  // The terminal runs here when a path here is one of its Project's.
  const here = (path: string) => file && device?.local(file(path))
  return paths.every(here) ? { paths } : { why: NOT_HERE }
}

function ofFiles(
  files: readonly ProjectFile[],
  project: ProjectId,
  device: PaneProps<unknown>["device"]
): Dropped {
  const why = files
    .map((one) => device?.across(one, project))
    .find((words) => words !== undefined)
  return why ? { why } : { paths: files.map((one) => one.path) }
}

/** `path` as its shell reads it whole: as it is when it holds no letter
 * the shell reads; else a Windows path in double quotes, as cmd and
 * PowerShell read them and no Windows name holds, and any other in
 * single quotes, as a POSIX shell does. */
export function quoted(path: string): string {
  if (/^[\w@%+=:,./-]+$/.test(path)) return path
  if (/^[A-Za-z]:\\|^\\\\/.test(path)) return `"${path}"`
  return `'${path.replaceAll("'", `'\\''`)}'`
}

/** What a drop of `paths` types: each quoted, a space after each. */
export function typedOf(paths: readonly string[]): string {
  return paths.map((path) => `${quoted(path)} `).join("")
}
