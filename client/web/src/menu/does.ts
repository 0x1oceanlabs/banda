/** What a row of the Banda menu does while the menu stays (`here`). */
import { useEffect, useLayoutEffect, useRef } from "react"
import { toast } from "@banda/ui/components/sonner"
import { useAct } from "@banda/ui/hooks/use-act"
import { problem as problemOf } from "@banda/ui/lib/words"
import type { Did } from "@banda/ui/module"

/** Does it, one at a time, and answers with what it did; none where it was
 * refused, which `problem` says, or a toast that names it once the menu is
 * shut. One that leaves its source goes `back`, unless the Person has left
 * `path`, where it was done, meanwhile. */
export function useDoes(path: unknown) {
  const { busy, problem, act, clear } = useAct()
  const standing = useRef(path)
  useLayoutEffect(() => {
    standing.current = path
  }, [path])
  const gone = useRef(false)
  useEffect(() => {
    gone.current = false
    return () => void (gone.current = true)
  }, [])
  const does = async (
    what: () => Promise<string | Did>,
    name: string | undefined,
    back: () => void
  ): Promise<string | undefined> => {
    const did = await act(() =>
      what().catch((error) => {
        if (gone.current) toast.error(problemOf(error, name))
        throw error
      })
    )
    if (did === undefined || typeof did === "string") return did
    if (standing.current === path) back()
    return did.did
  }
  return { busy, problem, does, clear }
}
