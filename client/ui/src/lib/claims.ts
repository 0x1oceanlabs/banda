/**
 * Which App opens a web address in Banda (ADR 0154, decision 2): each App
 * claims the addresses it shows, as `pulls` a pull request's, and a link
 * a Pane follows asks here first. The window gives every module's claims
 * to what it draws (`LinkClaims`); it names no App for them.
 */
import type { Engine, JsonValue, ProjectId } from "@banda/contract"
import {
  type ComponentType,
  createContext,
  createElement,
  type ReactNode,
  useContext,
} from "react"
import type { Runs } from "../pane"

/** An App's claim on some web addresses. */
export type LinkClaim = {
  /** Whether it opens `url`. */
  claims: (url: URL) => boolean
  /** The action that opens it, which takes `{address, project}`. */
  action: string
  /** What says of it under the pointer, before a click (ADR 0154,
   * decision 3); none, the link's own hint. */
  Card?: ComponentType<CardProps>
}

/** What a claim's card is given: the address, and whose engine reads it. */
export type CardProps = { address: string; project: ProjectId; engine: Engine }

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

/** The card of `address` under the pointer, as the App that claims it
 * draws it; none where no claim has one. */
export function cardOf(
  claims: readonly LinkClaim[],
  address: string,
  project: ProjectId,
  engine: Engine,
  runs?: (action: string, args: { [key: string]: JsonValue }) => Runs
): ReactNode {
  const Card = claimOf(claims, address, project, runs)?.Card
  return Card ? createElement(Card, { address, project, engine }) : null
}
