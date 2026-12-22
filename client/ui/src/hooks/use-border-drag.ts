import { type PointerEvent as Press, useLayoutEffect, useRef } from "react"
import { THRESHOLD } from "../lib/borders"

/** One hand sizes one border. A click's shake moves nothing, even
 * across a magnet. Only letting go after a drag commits. Losing the
 * pointer, Esc or removing the border undoes any preview (#5054). */
export function useBorderDrag() {
  const cancel = useRef<() => void>(undefined)
  useLayoutEffect(() => () => cancel.current?.(), [])

  return (
    press: Press<HTMLElement>,
    axis: "width" | "height",
    move: (by: number) => void,
    finish: (keep: boolean) => void
  ): boolean => {
    const root = document.documentElement
    if (press.button !== 0 || root.dataset.drag !== undefined) return false
    press.preventDefault()
    const handle: HTMLElement = press.currentTarget
    const id = press.pointerId
    handle.setPointerCapture(id)
    root.dataset.drag = axis
    const coordinate = axis === "width" ? "clientX" : "clientY"
    const start = press[coordinate]
    let pulled = false
    const listeners = new AbortController()
    const { signal } = listeners
    const end = (keep: boolean) => {
      listeners.abort()
      cancel.current = undefined
      delete root.dataset.drag
      if (handle.hasPointerCapture(id)) handle.releasePointerCapture(id)
      finish(keep && pulled)
    }
    cancel.current = () => end(false)
    handle.addEventListener(
      "pointermove",
      (event) => {
        if (event.pointerId !== id) return
        const by = event[coordinate] - start
        pulled ||= Math.abs(by) >= THRESHOLD
        if (pulled) move(by)
      },
      { signal }
    )
    const release = (event: PointerEvent) => {
      if (event.pointerId === id) end(event.type === "pointerup")
    }
    handle.addEventListener("pointerup", release, { signal })
    handle.addEventListener("pointercancel", release, { signal })
    handle.addEventListener("lostpointercapture", release, { signal })
    window.addEventListener(
      "keydown",
      (event) => {
        if (event.key !== "Escape") return
        event.preventDefault()
        event.stopPropagation()
        end(false)
      },
      { capture: true, signal }
    )
    return true
  }
}
