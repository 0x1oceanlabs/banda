/**
 * Which App opens a web address in Banda (ADR 0154, decision 2): each App
 * claims the addresses it shows, as `pulls` a pull request's, and a link
 * a Pane follows asks here first. The window gives every module's claims
 * to what it draws (`LinkClaims`); it names no App for them.
 */
import type { JsonValue, ProjectId } from "@banda/contract"
import { createContext, useContext } from "react"
import type { Runs } from "../pane"

/** An App's claim on some web addresses. */
export type LinkClaim = {
  /** Whether it opens `url`. */
  claims: (url: URL) => boolean
  /** The action that opens it, which takes `{address, project}`. */
  action: string
}

const Claimed = createContext<readonly LinkClaim[]>([])

/** Gives the modules' claims to what is drawn under it. */
export const LinkClaims = Claimed.Provider

/** The claims of the window's modules. */
export const useLinkClaims = (): readonly LinkClaim[] => useContext(Claimed)

/** The claim that opens `address` in `project`, the first whose action
 * runs there (`runs`, as a Pane's): none for one no App opens, one whose
 * App that Project's engine has not, or no web address at all. */
export function claimOf(
  claims: readonly LinkClaim[],
  address: string,
  project: ProjectId,
  runs?: (action: string, args: { [key: string]: JsonValue }) => Runs
): LinkClaim | undefined {
  const url = URL.parse(address)
  if (!url || !/^https?:$/.test(url.protocol)) return undefined
  return claims.find(
    (claim) =>
      claim.claims(url) &&
      runs?.(claim.action, { address, project }).runs !== false
  )
}
