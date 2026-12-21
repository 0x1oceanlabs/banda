import { useRef } from "react"

/** Keep the picker live while a Project or machine saves. Its row owns
 * the writes so closing and reopening the popover keeps their order.
 * Each save resolves after writing or reporting a refusal. */
export function usePicks<T>(save: (pick: T) => Promise<unknown>) {
  const writing = useRef<Promise<unknown>>(Promise.resolve())
  return (pick: T) => {
    writing.current = writing.current.then(() => save(pick))
  }
}
