/**
 * The answer a number in the message box marks (#5759), by the rule of the
 * Banda menu's numbers: alone it chooses, with a word after it it is words,
 * and Enter acts.
 */
import { useState } from "react"
import { placeIn } from "@banda/ui/lib/keys"
import { useNumberIn } from "../composer/drafts"

/** The answer `thread`'s message box marks on a Question. Its number is of
 * the Question that has the keys (`keyed`) as it is written, and goes to
 * another, which may be a permission, only as Enter asks for it (`take`). */
export function useMarked(
  thread: string | null,
  keyed: boolean
): {
  /** Its place, -1 for none. */
  mark: number
  /** The place the number names, marked here or not. */
  named: number
  take: () => void
} {
  const number = useNumberIn(thread)
  const [written, setWritten] = useState({ number, here: false })
  if (written.number !== number) setWritten({ number, here: keyed })
  const named = placeIn(number)
  return {
    mark: keyed && written.here ? named : -1,
    named,
    take: () => setWritten({ number, here: true }),
  }
}
