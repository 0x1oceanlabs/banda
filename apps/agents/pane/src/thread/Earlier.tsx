/** The top of a Thread read in pages (P4-1): while entries come before
 * those it shows, it reads the page before them as it comes into view. */
import { useEffect, useRef } from "react"
import { Spinner } from "@banda/ui/components/spinner"
import type { ItemId } from "@banda/contract/agents"
import { useThreadAround } from "./context"

export function Earlier({ before }: { before: ItemId }) {
  const { acts } = useThreadAround()
  const top = useRef<HTMLDivElement>(null)
  const read = acts.readEarlier
  // Watched again for each page: one that came while the top still shows
  // reads the next.
  useEffect(() => {
    const at = top.current
    if (!at || !read) return
    const seen = new IntersectionObserver((seeing) => {
      if (seeing.some((one) => one.isIntersecting)) void read()
    })
    seen.observe(at)
    return () => seen.disconnect()
  }, [before, read])
  return (
    <div
      ref={top}
      className="flex justify-center"
      aria-label="Reading earlier entries"
    >
      <Spinner />
    </div>
  )
}
