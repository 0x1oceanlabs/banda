/**
 * The words of where a Thread stands, where more than its Mark says it:
 * the word of its call, on its card's second line in the sidebar and at
 * its Pane's head in the card (ADR 0098, decision 8; #2742, row 36), and
 * what that head says whole. One place, so a card and a head never call
 * one Thread two things. Pure, so plain tests cover it.
 */
import { type CallColor, callColor } from "../components/banda-mark"
import type { Listed } from "../pane"
import { atOf, lookOf, STAND_WORDS, standOf, wokeAt } from "../status"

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
