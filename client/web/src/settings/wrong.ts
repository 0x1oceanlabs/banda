/**
 * What is wrong in each settings file, as the look's problems say it:
 * Settings says it at the row of its key, above the section, in its nav,
 * and in the list of files.
 */
import { useMemo } from "react"
import type { Problem } from "@banda/contract/look"
import { SCHEMAS } from "@banda/contract/settings"
import { nameAndFolder } from "@banda/ui/lib/paths"
import { useLookProblems } from "../look"

/** What is wrong in each settings file, and at which of its lines. */
export function useWrong(): Map<string, Problem[]> {
  const problems = useLookProblems()
  return useMemo(() => {
    const byFile = new Map<string, Problem[]>()
    for (const problem of problems) {
      const file = nameAndFolder(problem.path).name
      if (SCHEMAS[file])
        byFile.set(file, [...(byFile.get(file) ?? []), problem])
    }
    return byFile
  }, [problems])
}
