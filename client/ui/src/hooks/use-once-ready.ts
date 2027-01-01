import { useCallback, useLayoutEffect, useRef } from "react"

/** Asks for `value` once it is `ready`: as it is then, at once if it is. It
 * never comes once its part of the page is gone. */
export function useOnceReady<T>(ready: boolean, value: T): () => Promise<T> {
  const now = useRef({ ready, value })
  const waiting = useRef<((value: T) => void)[]>([])
  useLayoutEffect(() => {
    now.current = { ready, value }
    if (ready) for (const gives of waiting.current.splice(0)) gives(value)
  })
  return useCallback(
    () =>
      new Promise((gives) => {
        if (now.current.ready) gives(now.current.value)
        else waiting.current.push(gives)
      }),
    []
  )
}
