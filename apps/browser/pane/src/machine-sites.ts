/**
 * The sites Agents may use on a machine (ADR 0029, decision 7, B):
 * `browser.toml`'s `[agents.sites]` is the machine's (`x-class: machine`),
 * so Settings reads it through the engine of the machine it shows, as it
 * writes it there, and reads it again as that engine says the file
 * changed (#1756).
 */
import type { Engine } from "@banda/contract"
import { BROWSER_FILE, type SiteRule } from "@banda/contract/browser"

export type Sites = Readonly<Record<string, SiteRule>>

/** The sites as `values` of a read says them: none where it says none. */
const sitesOf = (values: unknown): Sites => {
  const sites = (values as { sites?: unknown } | null | undefined)?.sites
  return sites && typeof sites === "object" ? (sites as Sites) : {}
}

/**
 * Follows the sites of `engine`'s machine until the return is called:
 * `heard` hears them as first read, and again each time its engine says
 * `browser.toml` changed. A read refused, as while its machine is away,
 * says nothing.
 */
export function followSites(
  engine: Engine,
  heard: (sites: Sites) => void
): () => void {
  let current = true
  const read = () =>
    engine.call("keys.settings_read", { file: BROWSER_FILE.name }).then(
      ({ values }) => current && heard(sitesOf(values)),
      () => undefined
    )
  const stop = engine.stream(
    undefined,
    "keys.settings_changed",
    {},
    ({ file }) => {
      if (file === BROWSER_FILE.name) void read()
    },
    () => undefined
  )
  void read()
  return () => {
    current = false
    stop()
  }
}
