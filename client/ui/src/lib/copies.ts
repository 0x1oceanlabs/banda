/** Which Copy of a Project a file is in (ADR 0145, decision 10). */
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import { isInside, isWhole } from "./paths"

/**
 * The Copy of `project` that holds `path`, by its name, as `engine`, the
 * session of the Project's machine, lists them: what is asked of that file
 * is asked in it (`Engine.in`), as a member is held to the folder a call
 * is in. None for a path in no Copy or from the Project's folder, and
 * where no list is given.
 */
export async function copyHolding(
  engine: Engine,
  project: ProjectId,
  path: string,
  options: { once?: boolean } = {}
): Promise<string | undefined> {
  if (!isWhole(path)) return undefined
  const copies = await engine
    .call("projects.copies", { project }, options)
    .catch((error: unknown) => {
      if (error instanceof Refused) return []
      throw error
    })
  return copies.find(({ folder }) => isInside(path, folder))?.name
}
