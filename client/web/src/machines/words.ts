/**
 * A machine in words, as the Window says it wherever it shows one (ADR
 * 0095; ADR 0098, decision 18): Settings → Machines, a machine's card, a
 * Thread's card and the sidebar foot's machines. Its state, its build,
 * what it says it is, how long it has been out of reach, and how its dot
 * stands. Pure, so plain tests cover it.
 */
import { above } from "@banda/contract/version"
import { cleanText } from "@banda/ui/hooks/use-status"
import { short } from "@banda/ui/lib/words"
import {
  awaySince,
  buildName,
  HERE,
  type HostState,
  isKnown,
  otherBuild,
  type Shown,
} from "@banda/core"

export { THIS_MACHINE } from "@banda/core"

/** A machine's state in a word or two, on its row in Settings. */
export function stateWords(state: HostState): string {
  switch (state.state) {
    case "connecting":
      return "connecting"
    case "signin":
      return "sign in to Tailscale"
    case "live": {
      // Its build is not known before its own engine says it, where no
      // ssh did (ADR 0152), nor a page's own where it was built by hand:
      // then nothing is said of it.
      const known = isKnown(state) && isKnown(state.own)
      const build = otherBuild(state) ? "other build" : "same build"
      // The slower road is named; its door on the tailnet says nothing.
      return `live${known ? ` · ${build}` : ""}${state.route === "ssh" || state.route === "relay" ? ` · via ${state.route}` : ""}`
    }
    case "away":
      return "away"
    case "stopped":
      return "stopped"
    case "refused":
      return "refused"
  }
}

/** How this window reaches live machine `name` (ADR 0124, decision 4):
 * the road in a word with its last round trip of `took` ms, and where
 * that road goes; none while it is not live or says no road. */
export function routeWords(
  state: HostState,
  name: string,
  took?: number
): { road: string; about: string } | undefined {
  if (state.state !== "live" || state.route === undefined) return undefined
  const time = took === undefined ? "" : ` · ${Math.round(took)} ms`
  if (state.route === "tailnet")
    return {
      road: `tailnet${time}`,
      about: `At ${name}'s door on the tailnet.`,
    }
  if (state.route === "relay")
    return {
      road: `relay${time}`,
      about: `Through its relay, by its host key: ${name}'s door on the tailnet does not answer.`,
    }
  return {
    road: `ssh${time}`,
    about: `Through an ssh forward: ${name}'s door on the tailnet does not answer.`,
  }
}

/** A live machine's build beside this window's: "1763, same as here",
 * or both (`otherBuild`); none while it is not live, as only then is it
 * known. */
export function buildWords(state: HostState): string | undefined {
  if (state.state !== "live") return undefined
  // Not known before its own engine says it (ADR 0152).
  if (!isKnown(state)) return undefined
  if (!isKnown(state.own)) return buildName(state)
  return otherBuild(state) ?? `${buildName(state)}, same as here`
}

/** The most characters a machine's model or system shows. */
const FACT_MOST = 40

/** What a machine says it is, its model and its system, each cleaned
 * as its name is, on one line; empty where it says neither. */
export const factsWords = (said: readonly unknown[]): string =>
  said
    .map((one) => cleanText(one, FACT_MOST))
    .filter(Boolean)
    .join(" · ")

/** Since when a machine is out of the Window's reach, and whether it is
 * stopped there rather than away. */
export type Away = { since: number; stopped?: boolean }

/** How long a machine has been out of reach at `now`, by a card's short
 * steps (ADR 0098, decision 18): "away 12m", "stopped 3m", and in its
 * first minute "away". */
export function awayShort({ since, stopped }: Away, now: number): string {
  const ago = short(since, now)
  const word = stopped ? "stopped" : "away"
  return ago === "now" ? word : `${word} ${ago}`
}

/** How a machine's dot stands in the sidebar's foot: reached; out of
 * reach, away, stopped or reaching it; waiting on its Person to sign in;
 * or refused. */
export type Standing = "live" | "away" | "asks" | "refused"

export function standingOf({ state }: HostState): Standing {
  switch (state) {
    case "live":
      return "live"
    case "signin":
      return "asks"
    case "refused":
      return "refused"
    default:
      return "away"
  }
}

/** How a live machine stands: "live", or "other build". */
const liveWords = (state: Shown["state"]) =>
  otherBuild(state) ? "other build" : "live"

/**
 * What the foot's machines say of host `shown` at `now`, after its name
 * (ADR 0098, decision 18): "live", or "other build"; "connecting"; out of
 * reach, since when it was last heard, as its cards say it, "away 12m";
 * "sign in to Tailscale"; or "refused", why in its tooltip.
 */
export function footWords(shown: Shown, now: number): string {
  const { state } = shown
  switch (state.state) {
    case "live":
      return liveWords(state)
    case "away":
    case "stopped": {
      const since = awaySince(shown) ?? now
      return awayShort({ since, stopped: state.state === "stopped" }, now)
    }
    default:
      return stateWords(state)
  }
}

/** How machine `shown` stands on the card of where a Task works, out of
 * reach for `away` (`useAwayFor`): "this machine" and "live" while it is
 * live, "other build", "away · 40 min"; else as Settings says it. */
export function whereWords({ name, state }: Shown, away?: string): string {
  if (state.state !== "live") return away ? `away · ${away}` : stateWords(state)
  if (name === HERE) return "this machine"
  return liveWords(state)
}

/** What that card says of it beyond how it stands: why Banda there
 * refused, or that this machine's own restarts. Another that is away only
 * stopped answering, which "away · 40 min" says already. */
export const whereWhy = ({ name, state }: Shown): string | undefined =>
  state.state === "refused" || (state.state === "away" && name === HERE)
    ? state.why
    : undefined

/** The words of `text` alone, a space at each end: for one in another. */
const wordsIn = (text: string) =>
  ` ${text.replace(/[^\p{L}\p{N}-]+/gu, " ").trim()} `

/** Why machine `name` is out of reach, `why` as its road says it ("it
 * stopped answering through ssh: it answered no ping twice"), in one
 * sentence of the machine; the whole of it is its tooltip. It reads the
 * engine's English (`ended` in the network's holding.rs) until the cause
 * comes as a type (#5904). */
export function whyWords(name: string, why: string): string {
  if (/\bstopped answering\b/.test(why)) return `${name} stopped answering.`
  if (why.startsWith("it ")) return `${name}${why.slice(2)}`
  // Its door's address names it too, and not as who it is about.
  const named = !why.startsWith("its ") && wordsIn(why).includes(wordsIn(name))
  return named ? why : `${name}: ${why}`
}

/** The two Bandas of a live machine whose engine said what this window
 * cannot read (#2026): its build and version, and this window's. */
export type Bandas = Pick<
  Extract<HostState, { state: "live" }>,
  "build" | "version" | "own"
>

/** Which of two Bandas is older, by their versions; none for two builds
 * of one version, or one Banda publishes no version of. */
function olderOf({ version, own }: Bandas): "there" | "here" | undefined {
  if (!version || !own.version) return undefined
  if (above(own.version, version)) return "there"
  if (above(version, own.version)) return "here"
  return undefined
}

/** What a card of that machine says after its name, dimmed as an away
 * one's (#2026, Roma's A): "older Banda", "newer Banda" or "other Banda";
 * where the two are one as far as is known, "not checked yet" (#3916). */
export function unfitShort(bandas: Bandas): string {
  const older = olderOf(bandas)
  if (older === "there") return "older Banda"
  if (older === "here") return "newer Banda"
  return otherBanda(bandas) ? "other Banda" : "not checked yet"
}

/** The two, as `otherBuild` says them, where they are known to differ. */
export const otherBanda = (bandas: Bandas): string | undefined =>
  otherBuild({ state: "live", name: "", ...bandas } as HostState)

/** The whole of it, for the card's tooltip and its toast: first what to
 * do, which a toast never cuts (#3914), or what happened where neither
 * is known to be the older; then why, or where to look. */
export function unfitSaid(
  bandas: Bandas | undefined,
  name: string
): { title: string; why: string } {
  const older = bandas && olderOf(bandas)
  if (older) {
    const [title, is] =
      older === "there"
        ? [`Update Banda on ${name}`, "older"]
        : ["Update this Banda", "newer"]
    const runs = `${name} runs Banda ${buildName(bandas)}`
    return { title, why: `${runs}, ${is} than this window's.` }
  }
  const builds = bandas && otherBanda(bandas)
  return {
    title: `${name}'s Banda said something this window cannot read`,
    why: builds
      ? `${builds}: put both on one build.`
      : "What broke is in Settings → Problems.",
  }
}

/** The whole of it in one line, the card's tooltip. */
export function unfitTip(bandas: Bandas | undefined, name: string): string {
  const { title, why } = unfitSaid(bandas, name)
  return `${title}. ${why}`
}
