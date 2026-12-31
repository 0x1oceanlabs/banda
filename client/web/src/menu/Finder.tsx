import { memo, useCallback, useEffect } from "react"
import type { MenuAt, MenuRow, Over, Source } from "@banda/ui/module"

/** One source, finding for the menu; what it found leaves with it. Kept
 * while another is heard. */
export const Finder = memo(function Finder({
  source,
  words,
  at,
  hear,
}: {
  source: Source
  words: string
  at: MenuAt
  hear: (id: string, said?: Heard) => void
}) {
  const { id, Find } = source
  const found = useCallback(
    (rows: readonly MenuRow[], asking = false, over?: Over) =>
      hear(id, { rows, asking, over }),
    [hear, id]
  )
  useEffect(() => () => hear(id), [hear, id])
  return <Find words={words} at={at} found={found} />
})

/** What a source said last, as `FindProps.found` takes it. */
export type Heard = { rows: readonly MenuRow[]; asking: boolean; over?: Over }
