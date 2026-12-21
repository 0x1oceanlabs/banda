/**
 * The message box's rule (#4422): what it holds as the Person writes,
 * sends, and hears what became of it. The box is the app's; sending is
 * the Thread's, in the page (`Bridge.written`), so this keeps no rule of
 * a Task.
 */
import type { Went } from "./page"

/** What the box holds. */
export type Box = {
  /** What is written and not sent. */
  text: string
  /** What was sent and has no word yet: nothing else goes meanwhile. */
  going?: string
  /** What became of the last one that has no `sent`, in words; its text
   * is back in `text`. */
  unsent?: string
  /** The machine and Project of a failed start. A draft can move, but
   * it can only be retried where the Person sent it. */
  to?: string
}

export const EMPTY: Box = { text: "" }

/** What happens to a box. */
export type Does =
  | { does: "typed"; text: string }
  /** The Person sent what is written. */
  | { does: "sent" }
  /** What became of what was going. */
  | { does: "went"; went: Went; to?: string }
  /** The page would put this in the box (`PageTells`' `writes`). */
  | { does: "writes"; text: string; quote?: true }

/** Whether the box sends now: something is written, and nothing is on
 * its way. */
export const sends = (box: Box): boolean =>
  box.going === undefined && box.text.trim() !== ""

/** New has a shared draft until the first message makes a Task. A
 * follow-up belongs in that Task's own box, never in the next New. */
export const editable = (box: Box, to?: string) =>
  to === undefined || box.going === undefined

export const retry = (box: Box, to?: string) =>
  box.to === to ? box.unsent : undefined

/** `text` as a quotation, in markdown: each line after `> `, and a line
 * free under it to answer on. */
const quoted = (text: string) =>
  `${text
    .split("\n")
    .map((line) => `> ${line}`)
    .join("\n")}\n\n`

/** `more` under `text`, on a line of its own where both are there. */
export const under = (text: string, more: string) =>
  text && more ? `${text}\n${more}` : text || more

/** The box after `did`. */
export function boxed(box: Box, did: Does): Box {
  switch (did.does) {
    case "typed":
      // Why the last one did not go is said until the Person writes on:
      // the words were about the text as it was.
      return { text: did.text, going: box.going }
    case "sent":
      // What is sent leaves the box at once, and with it the word of
      // the one before.
      return sends(box) ? { text: "", going: box.text.trim() } : box
    case "went":
      if (box.going === undefined) return box
      // What did not go is back before what was written since.
      return "sent" in did.went
        ? { text: box.text }
        : {
            text: under(box.going, box.text),
            unsent: did.went.unsent,
            to: did.to,
          }
    case "writes":
      return {
        ...box,
        text: under(box.text, did.quote ? quoted(did.text) : did.text),
      }
  }
}
