import { type RefObject, useEffect, useState } from "react"

/** Hears how wide `element` is, at once and as it is resized, until the
 * function it returns is called. */
export function watchWidth(
  element: HTMLElement,
  heard: (width: number) => void
): () => void {
  const seen = new ResizeObserver(([entry]) =>
    heard(entry?.contentRect.width ?? 0)
  )
  seen.observe(element)
  return () => seen.disconnect()
}

/**
 * Whether the element `of` is at least `px` wide, kept current as it is
 * resized: a render only when that flips. False till it is measured.
 */
export function useWiderThan(
  of: RefObject<HTMLElement | null>,
  px: number
): boolean {
  const [wider, setWider] = useState(false)
  useEffect(() => {
    const own = of.current
    if (!own) return
    return watchWidth(own, (width) => setWider(width >= px))
  }, [of, px])
  return wider
}
