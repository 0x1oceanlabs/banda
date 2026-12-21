/** What `scripts/lucide-icons.mjs` writes, said by hand: read from the
 * file, its type alone is a second's work in every package. */
import type { IconNode } from "lucide-react"

/** An icon: its name, its groups, the words it is found by, the names it
 * had before, and its drawing. */
export type IconLine = [
  name: string,
  groups: string[],
  words: string[],
  was: string[],
  node: IconNode,
]

declare const icons: {
  /** The `lucide-react` it was written from. */
  version: string
  /** Each group's title, by its name. */
  groups: Record<string, string>
  icons: IconLine[]
}
export default icons
