/** Which Banda a machine runs, and whether it is this window's. */
import { isReleased, numberOf } from "@banda/contract/version"
import type { HostState } from "./device"

/** A Banda's build, as its engine says it. */
export type Build = { build: string | null; version: string | null }

/** Whether anything of `build` is known. */
export const isKnown = ({ build, version }: Build): boolean =>
  build !== null || version !== null

/** Whether `a` and `b` are one Banda: by the version alone where a release
 * names it, as its builds for two systems have ids of their own (#2033);
 * else by the build too, as two checkouts of one version are two. */
export const sameBuild = (a: Build, b: Build): boolean =>
  a.version === b.version &&
  ((a.version !== null && isReleased(a.version)) || a.build === b.build)

/** A build as its words: its version's number, `1751` (ADR 0141,
 * decision 1); else its build's id, as of a checkout's Banda Local, whose
 * version no release names. */
export const buildName = ({ build, version }: Build): string =>
  version !== null && isReleased(version)
    ? numberOf(version)
    : (build?.slice(0, 7) ?? version ?? "?")

/** The words for a live host of another build than this window's:
 * `1751 vs 1763`, its own first. None for the same build, nor before both
 * are known: a machine joined at its door says its build in its engine's
 * welcome, and a page built by hand knows none of its own. */
export function otherBuild(state: HostState): string | undefined {
  if (state.state !== "live") return undefined
  const { own } = state
  if (sameBuild(state, own) || !isKnown(state) || !isKnown(own))
    return undefined
  return `${buildName(state)} vs ${buildName(own)}`
}
