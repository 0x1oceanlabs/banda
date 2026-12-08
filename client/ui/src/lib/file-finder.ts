/**
 * Finds the files paths name, one path at a time for whoever draws it,
 * the paths asked for together sent in one call (ADR 0063, decision 2):
 * all of a reply's at once, at most 200 in a call, as `files.locate`
 * looks at no more and a path past them would come back as naming no
 * file.
 */
import type { Located } from "@banda/contract/files"
import { together } from "./together"

/** `find` for one path, each file matched to its path by `asked`, as the
 * answer holds only the paths that name one; a file found is kept, a path
 * with none is asked about again after a while. */
export function finder(
  find: (paths: string[]) => Promise<Located[]>
): (path: string) => Promise<Located | null> {
  return together(async (paths) => {
    const named = new Map((await find(paths)).map((file) => [file.asked, file]))
    return paths.map((path) => named.get(path) ?? null)
  })
}
