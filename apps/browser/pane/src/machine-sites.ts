/**
 * The sites Agents may use on a machine (ADR 0029, decision 7, B):
 * `browser.toml`'s `[agents.sites]` is the machine's (`x-class: machine`),
 * so Settings reads it through the engine of the machine it shows, as it
 * writes it there (#1756).
 */
import type { Engine } from "@banda/contract"
import { BROWSER_FILE, type SiteRule } from "@banda/contract/browser"
import {
  type MachineFiles,
  useMachineFiles,
} from "@banda/ui/hooks/use-machine-files"

type Sites = Readonly<Record<string, SiteRule>>

const FILES = [BROWSER_FILE.name]

/** The sites as a machine's `files` say them, each allowed or denied:
 * none where its `browser.toml` says none, and undefined until it is
 * read. */
export const sitesOf = (files: MachineFiles): Sites | undefined => {
  const read = files[BROWSER_FILE.name]
  if (!read) return undefined
  const sites = (read.values as { sites?: unknown } | null | undefined)?.sites
  if (!sites || typeof sites !== "object") return {}
  return Object.fromEntries(
    Object.entries(sites).filter(
      ([, rule]) => rule === "allow" || rule === "deny"
    )
  ) as Sites
}

/** The sites of `engine`'s machine, followed while drawn; the last read
 * while it is away, and none till the first. */
export const useSites = (engine: Engine): Sites | undefined =>
  sitesOf(useMachineFiles(engine, FILES))
