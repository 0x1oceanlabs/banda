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

/** The sites as `values` of a read says them, each allowed or denied:
 * none where it says none. */
const sitesOf = (values: unknown): Sites => {
  const sites = (values as { sites?: unknown } | null | undefined)?.sites
  if (!sites || typeof sites !== "object") return {}
  return Object.fromEntries(
    Object.entries(sites).filter(
      ([, rule]) => rule === "allow" || rule === "deny"
    )
  ) as Sites
}

/**
 * Follows the sites of `engine`'s machine until the return is called:
 * its engine says each machine file as it is first, and again as it
 * changes, and `heard` hears `browser.toml`'s sites as they read
 * otherwise, of the newest read only. A read refused, as while its
 * machine is away, says nothing.
 */
export function followSites(
  engine: Engine,
  heard: (sites: Sites) => void
): () => void {
  // Each read's number: an answer counts while its read is the last, and
  // none after the return was called, which counts one more.
  let asked = 0
  let said: string | undefined
  const read = () => {
    const mine = ++asked
    void engine.call("keys.settings_read", { file: BROWSER_FILE.name }).then(
      ({ values }) => {
        if (mine !== asked) return
        const sites = sitesOf(values)
        const now = JSON.stringify(sites)
        if (now === said) return
        said = now
        heard(sites)
      },
      () => undefined
    )
  }
  const stop = engine.stream(
    undefined,
    "keys.settings_changed",
    {},
    ({ file }) => {
      if (file === BROWSER_FILE.name) read()
    },
    () => undefined
  )
  return () => {
    asked += 1
    stop()
  }
}
