import { useEffect, useRef, useState } from "react"

/** A signal aborted once `key` changes, or the view goes: a moment after
 * its effect goes, unless it comes again at once, as React's strict mode
 * has it do. */
export function useSignal(key: string | null | undefined): AbortSignal {
  const [held, setHeld] = useState(() => ({
    key,
    controller: new AbortController(),
  }))
  if (held.key !== key) setHeld({ key, controller: new AbortController() })
  const going = useRef<{ controller: AbortController; timer: number }>(null)
  useEffect(() => {
    const { controller } = held
    if (going.current?.controller === controller)
      clearTimeout(going.current.timer)
    return () => {
      going.current = {
        controller,
        timer: window.setTimeout(() => controller.abort()),
      }
    }
  }, [held])
  return held.controller.signal
}
