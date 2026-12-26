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
import { asUrl } from "./as-url"
import { linkHint, outsideHint } from "./links"
import { together } from "./together"

/** An App's claim on some web addresses. */
export type LinkClaim = {
  /** Whether it opens `url`. */
  claims: (url: URL) => boolean
  /** The action that opens it, which takes `{address, project}`. */
  action: string
  /** What says of it under the pointer, before a click (ADR 0154,
   * decision 3); none, the link's own hint. */
  Card?: ComponentType<CardProps>
  /** What it opens written bare, as `#12` of a pull request (ADR 0154,
   * decision 1); none, only its addresses. */
  names?: Names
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

/** Whose words a claim is asked about: the Project's, of its engine. */
export type NamedAt = { project: ProjectId; engine: Engine }

/** The bare words a claim knows the addresses of. */
export type Names = {
  /** Whether `word` reads as its own; whether it names anything, its
   * engine says. */
  own: (word: string) => boolean
  /** The address of each of `words`, all its own, in their order: null
   * for one that names nothing there. Asked once for all of a reply's. */
  ask: (words: string[], at: NamedAt) => Promise<Array<string | null>>
  /** How long a word that names nothing is left a word, in ms, where
   * asking again is dear; a short while without it. */
  rests?: number
}

/** The address a bare word names in `at`'s Project, as the first claim
 * whose own it is says; a claim that fails knows none. Each claim is
 * asked apart, so a slow one keeps no other's words waiting. */
export function namedBy(
  claims: readonly LinkClaim[],
  at: NamedAt
): (word: string) => Promise<string | null> {
  const naming = claims.flatMap(({ names }) =>
    names
      ? [
          {
            own: names.own,
            ask: together((words) => names.ask(words, at), names.rests),
          },
        ]
      : []
  )
  return async (word) =>
    (await naming.find((names) => names.own(word))?.ask(word)) ?? null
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
  const url = asUrl(address)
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
