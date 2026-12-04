/**
 * Which App opens a web address in Banda (ADR 0154, decision 2): each App
 * claims the addresses it shows, as `pulls` a pull request's and the
 * browser every page no other claims, and a link a Pane follows is
 * routed here and nowhere else (`linksOf`). The window gives every
 * module's claims to what it draws (`LinkClaims`); neither it, nor this
 * file, nor a Pane names an App for them.
 */
import type { Engine, JsonValue, ProjectId } from "@banda/contract"
import {
  type ComponentType,
  createContext,
  createElement,
  type ReactNode,
  useContext,
} from "react"
import type { PaneProps, Runs } from "../pane"
import { linkHint, outsideHint } from "./links"

/** An App's claim on some web addresses. */
export type LinkClaim = {
  /** Whether it opens `url`. */
  claims: (url: URL) => boolean
  /** The action that opens it, which takes `{address, project}`. */
  action: string
  /** What says of it under the pointer, before a click (ADR 0154,
   * decision 3); none, the link's own hint. */
  Card?: ComponentType<CardProps>
  /** It claims what no other claim does, as the browser every page: it
   * is asked last, whatever its module's place. */
  rest?: true
}

/** The modules' claims in the order they are asked: those of some
 * addresses first, then those of the rest. */
export function ordered(claims: readonly LinkClaim[]): LinkClaim[] {
  return [
    ...claims.filter((claim) => !claim.rest),
    ...claims.filter((claim) => claim.rest),
  ]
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

/** How a Pane's web links open (ADR 0106, law 3; ADR 0154, decision 3). */
export type WebLinks = {
  /** Opens `address` in Banda, in the App that claims it; with `outside`,
   * or where none does, in this device's browser. */
  open: (address: string, outside: boolean) => void
  /** Whether an App opens it in Banda. */
  inBanda: (address: string) => boolean
  /** Whether it opens from this device at all. */
  opensHere: (address: string) => boolean
  /** What it says under the pointer. */
  title: (address: string) => string
}

/** The web links of a Pane in `project`, from what the Pane holds. Each
 * goes through the router, so no link leaves the Pane past it: an
 * address of another machine's own, as `localhost` on arc, says whose it
 * is instead (the window's `link.open`). */
export function linksOf(
  { run, runs }: Pick<PaneProps<unknown>, "run" | "runs">,
  project: ProjectId,
  claims: readonly LinkClaim[]
): WebLinks {
  // Where nothing runs actions, nothing opens in Banda.
  const claimed = (address: string) =>
    run === undefined ? undefined : claimOf(claims, address, project, runs)
  const refused = (address: string) => {
    const opens = runs?.("link.open", { url: address })
    return opens && !opens.runs ? opens.why : undefined
  }
  return {
    inBanda: (address) => claimed(address) !== undefined,
    opensHere: (address) => refused(address) === undefined,
    open: (address, outside) => {
      const claim = outside ? undefined : claimed(address)
      if (claim) run?.(claim.action, { address, project })
      else run?.("link.open", { url: address })
    },
    title: (address) =>
      claimed(address)
        ? linkHint(address)
        : (refused(address) ?? outsideHint(address)),
  }
}
