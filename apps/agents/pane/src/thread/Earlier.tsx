/** The top of a Thread read in pages (P4-1): while entries come before
 * those it shows, it reads the page before them as it comes into view. */
import { useEffect, useRef, useState } from "react"
import { Spinner } from "@banda/ui/components/spinner"
import type { ItemId } from "@banda/contract/agents"
import { useThreadAround } from "./context"

/** How long the top waits to read a page again, as one failed. */
const AGAIN = 2000

export function Earlier({ before }: { before: ItemId }) {
  const { acts } = useThreadAround()
  const top = useRef<HTMLDivElement>(null)
  const read = acts.readEarlier
  // A read that failed is watched for again a while later.
  const [tries, setTries] = useState(0)
  // Watched again for each page: one that came while the top still shows
  // reads the next.
  useEffect(() => {
    const at = top.current
    if (!at || !read) return
    let later: ReturnType<typeof setTimeout> | undefined
    const seen = new IntersectionObserver((seeing) => {
      if (!seeing.some((one) => one.isIntersecting)) return
      void read().then((did) => {
        if (!did) later = setTimeout(() => setTries((n) => n + 1), AGAIN)
      })
    })
    seen.observe(at)
    return () => {
      seen.disconnect()
      clearTimeout(later)
    }
  }, [before, read, tries])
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
