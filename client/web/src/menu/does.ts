/** What a row of the Banda menu does while the menu stays (`here`). */
import { useLayoutEffect, useRef } from "react"
import { Refused } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import { problem as problemOf } from "@banda/ui/lib/words"
import type { Did } from "@banda/ui/module"
import { useActAt } from "./act-at"

/** One act, told from another by its row and by its name: that of words sent
 * has the words, and `unsent` keeps them (`MenuRow.unsent`). */
export type Act = { id: string; name: string; unsent?: () => void }

/** Does it, one at a time, and answers with what it did; none where it was
 * refused, which `problem` says where it was done (`path`), or a toast that
 * names it once the Person has left there. Another meanwhile is not done, and
 * `problem` says what it waits for. One that leaves its source goes `back`,
 * unless the Person has gone or typed meanwhile. */
export function useDoes(path: object, words: string) {
  const { problem, refuse, clear } = useActAt(path)
  const sending = useRef<Act>(undefined)
  const standing = useRef<object | undefined>(path)
  const typed = useRef(words)
  useLayoutEffect(() => void (typed.current = words), [words])
  useLayoutEffect(() => {
    standing.current = path
    // None stands once the menu is shut.
    return () => void (standing.current = undefined)
  }, [path])
  const does = async (
    what: () => Promise<string | Did>,
    act: Act,
    back: () => void
  ): Promise<string | undefined> => {
    const before = sending.current
    if (before) {
      const message = `“${before.name}” is still on its way`
      if (act.id !== before.id || act.name !== before.name)
        refuse(path, new Refused({ code: "invalid", message }))
      return undefined
    }
    sending.current = act
    const sent = typed.current
    try {
      const did = await what()
      clear()
      if (typeof did === "string") return did
      if (standing.current === path && typed.current === sent) back()
      return did.did
    } catch (error) {
      clear()
      const there = standing.current === path
      if (!there || typed.current !== sent) act.unsent?.()
      if (there) refuse(path, error)
      else toast.error(problemOf(error, act.name))
      return undefined
    } finally {
      sending.current = undefined
    }
  }
  return { problem, does, clear }
}
