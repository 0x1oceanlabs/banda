/**
 * The words of where a Thread stands, where more than its Mark says it:
 * the word of its call, on its card's second line in the sidebar and at
 * its Pane's head in the card (ADR 0098, decision 8; #2742, row 36), what
 * that head says whole, and what its Agent does at work. One place, so a
 * card and a head never call one Thread two things. Pure, so plain tests
 * cover it.
 */
import { type CallColor, callColor } from "../components/banda-mark"
import type { DoingKind } from "@banda/contract/agents"
import type { Listed } from "../pane"
import {
  atOf,
  type Does,
  lookOf,
  STAND_WORDS,
  standOf,
  wokeAt,
} from "../status"
import type { MarkDoing } from "./mark-state"
import { short, wakes } from "./words"

/** A call's word, neutral, in the text's colour. */
export type CallWord = "Asks" | "Held" | "Done" | "Failed" | "Woke"

/** Each call's word, by its colour. */
const WORDS: Readonly<Record<CallColor, CallWord>> = {
  attention: "Asks",
  destructive: "Failed",
  added: "Done",
  woke: "Woke",
}

/** The word of a call of `tone`: a held message's Question says Held
 * (ADR 0166, decision 3), any other its colour's word. */
export function callWord(
  tone: CallColor | undefined,
  held?: true
): CallWord | undefined {
  if (tone === "attention" && held) return "Held"
  return tone && WORDS[tone]
}

/** The word of `listed`'s call at `now`, as its card says it; none for
 * one that calls no one. */
export function callWordOf(listed: Listed, now: number): CallWord | undefined {
  return callWord(callColor(lookOf(listed, now).look), listed.heldMessage)
}

/**
 * What `listed`'s Pane's head says of where it stands at `now`, beside
 * its title: its call's word, else its place's, and since when, the
 * moment its card counts from (`atOf`): "Done 9m", "Asks 2m", "Open 3h".
 * Only where it is its Person's turn or open. At work the chat's end
 * says what it does; put off, waiting on a fact or archived, its Mark
 * says so and its card until when and on what.
 */
export function headOf(
  listed: Listed,
  now: number
): { word: string; since: number } | undefined {
  const stand = standOf(listed, now)
  if (stand !== "turn" && stand !== "open") return undefined
  return {
    word: callWordOf(listed, now) ?? STAND_WORDS[stand],
    since: atOf({ listed, stand, woke: wokeAt(listed, now) }),
  }
}

/** What line 2 says of a doing that works on nothing named (spec §2.6). */
const SAID: Partial<Record<MarkDoing, string>> = {
  think: "Thinks",
  reply: "Writes to you",
  compacting: "Compacting the context",
}

/** How line 2 says each kind of what a turn does to what it works on
 * (spec §2.6); a command, and a tool with no words of its own, is said by
 * what it works on alone. */
const VERBS: Partial<Record<DoingKind, (on: string) => string>> = {
  edit: (on) => `Edits ${on}`,
  read: (on) => `Reads ${on}`,
  search: (on) => `Searches “${on}”`,
  fetch: (on) => `Fetches ${on}`,
  delete: (on) => `Deletes ${on}`,
  move: (on) => `Moves ${on}`,
}

/**
 * What a working card says its Agent does at `now` (ADR 0098, decision 8;
 * spec §2.6), in `doesOf`'s order: "Usage limit · goes on at 15:00"; "No
 * events for 6m", by `ago`'s words for how long; "Compacting the
 * context"; what its turn does, "pnpm test", "Edits Row.tsx"; or, with
 * nothing named yet, that it works.
 */
export function worksWords(
  { doing, kind, on, at }: Does,
  now: number,
  ago: (at: number, now: number) => string = short
): string {
  // Only a limit and silence have a moment.
  if (at !== undefined)
    return doing === "limit"
      ? `Usage limit · goes on at ${wakes(at, now)}`
      : `No events for ${ago(at, now)}`
  const said = SAID[doing]
  if (said) return said
  if (on === undefined) return "Working"
  const verb = kind && VERBS[kind]
  return verb ? verb(on) : on
}

/** What line 2 says of the sub-agents at work, `said`, while its Agent
 * `does` what it does (ADR 0103, decision 32): before what its turn does,
 * as it says more, but after a usage limit and no events, which say that
 * the work does not go on. */
export function subagentsSaid(does: Does, said?: string): string | undefined {
  return does.doing === "limit" || does.doing === "stuck" ? undefined : said
}
