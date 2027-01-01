/**
 * The Person's own ssh config, as Banda reads it: only for the machines it
 * names, which Add suggests. Banda never writes it.
 */
import { DESTINATION } from "./hosts-file"
import { machineOf } from "./joined"
import type { Listed } from "./routes"

/** The Hosts of an ssh config's `text` to suggest for Add, in their
 * order, once each: no pattern (`*`, `?`, `!`), none that is not a
 * destination Banda takes, and none of a machine `taken` reaches already.
 * A Match names no Host. */
export function suggestionsOf(
  text: string,
  taken: readonly Listed[]
): string[] {
  const reached = new Set(
    taken.flatMap(({ ssh }) => (ssh === undefined ? [] : [machineOf(ssh)]))
  )
  const found = new Set<string>()
  for (const line of text.split(/\r?\n/)) {
    const [, keyword, rest = ""] =
      /^\s*(\w+)(?:\s*=\s*|\s+)(.*)$/.exec(line) ?? []
    if (keyword?.toLowerCase() !== "host") continue
    // A quoted name is one word, as ssh reads it; one with a space or a
    // quote left is no destination.
    for (const [word, quoted] of rest
      .replace(/\s#.*$/, "")
      .matchAll(/"([^"]*)"|\S+/g)) {
      const alias = quoted ?? word
      if (
        alias &&
        !/[*?!]/.test(alias) &&
        DESTINATION.test(alias) &&
        !reached.has(machineOf(alias))
      )
        found.add(alias)
    }
  }
  return [...found]
}
