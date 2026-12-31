/** What a row of the Banda menu does while the menu stays (`here`). */
import { useLayoutEffect, useRef } from "react"
import { Refused } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import { problem as problemOf } from "@banda/ui/lib/words"
import type { Did } from "@banda/ui/module"
import { useActAt } from "./act-at"
import type { Choice } from "./menu"

/** Does it, one at a time, and answers with what it did; none where it was
 * refused, which `problem` says where it was done (`path`), or a toast that
 * names it once the Person has left there. Another meanwhile is not done, and
 * `problem` says what it waits for. One that leaves its source goes `back`,
 * unless the Person has gone meanwhile. */
export function useDoes(path: object) {
  const { problem, refuse, clear } = useActAt(path)
  const sending = useRef<{ id?: string; name?: string }>(undefined)
  const standing = useRef<object | undefined>(path)
  useLayoutEffect(() => {
    standing.current = path
    // None stands once the menu is shut.
    return () => void (standing.current = undefined)
  }, [path])
  const does = async (
    what: () => Promise<string | Did>,
    /** The row that does it: two of one name are two acts. */
    row: Choice | undefined,
    back: () => void
  ): Promise<string | undefined> => {
    const id = row?.id
    const name = row?.kind === "found" ? row.row.title : undefined
    const before = sending.current
    if (before) {
      const message = `“${before.name ?? "The key"}” is still on its way`
      if (id !== before.id)
        refuse(path, new Refused({ code: "invalid", message }))
      return undefined
    }
    sending.current = { id, name }
    try {
      const did = await what()
      clear()
      if (typeof did === "string") return did
      if (standing.current === path) back()
      return did.did
    } catch (error) {
      clear()
      if (standing.current === path) refuse(path, error)
      else toast.error(problemOf(error, name))
      return undefined
    } finally {
      sending.current = undefined
    }
  }
  return { problem, does, clear }
}
