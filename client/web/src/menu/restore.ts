/**
 * A Project's file, as Add Project restores it (ADR 0184, #4239): what
 * opens it on this device, and what each step says over its rows. The
 * engine says what the file holds and where it may land (`projects.peek`);
 * this device's key is `seal.ts`'s, the window's one cipher.
 */
import type { Engine } from "@banda/contract"
import { monthDay } from "@banda/ui/lib/words"
import { fileKey } from "../devices/seal"
import { endingIn, type Restoring } from "./add"
import type { Branch } from "./menu"

/** This device's key for the file `from` on `engine`'s machine; none
 * where the file was not sealed to this device, as one made before it
 * said its key. */
export async function keyFor(
  engine: Engine,
  from: string
): Promise<{ key?: string }> {
  const { keys } = await engine.call("projects.sealed_to", { from })
  const key = await fileKey(keys)
  return key === undefined ? {} : { key }
}

/** Why the phrase step asks. */
export const PHRASE_NEEDED =
  "This device has nothing to open this file with yet: the file was made before it said its seal key. Open it with the recovery phrase, or open Banda on this device once and back the Project up again."

/** The field's words on the file's step. */
const FILE_PLACEHOLDER = "Path to a Project's .banda file"

/** The field's words on the phrase step. */
export const PHRASE_PLACEHOLDER = "The words of your recovery phrase"

/** What a step of a restore says over its rows, on the machine `on`. */
export function restoreLine(
  inside: Branch | undefined,
  on: string
): string | undefined {
  if (inside?.kind === "phrase") return PHRASE_NEEDED
  if (inside?.kind === "here")
    return `The Project ${inside.how.peeked.name} is on ${on} already. Restore it as a copy: a new Project beside it, with the Tasks the file holds.`
  if (inside?.kind !== "landing" && inside?.kind !== "vouch") return undefined
  const opened = openedLine(inside.how)
  return inside.kind === "landing"
    ? `${opened} The folder its work goes in on ${on}: empty, or not made yet.`
    : opened
}

/** What the file is, and how it opened. */
function openedLine({ peeked, opening }: Restoring): string {
  const by =
    "key" in opening
      ? "Opens on this device: it was sealed to its key."
      : "Opened by the recovery phrase."
  return `${peeked.name}, made ${monthDay(peeked.made_at)}. ${by}`
}

/** The field's words before it is typed into, on a restore's step. */
export function restorePlaceholder(
  inside: Branch | undefined,
  on: string
): string | undefined {
  if (inside?.kind === "phrase") return PHRASE_PLACEHOLDER
  if (endingIn(inside)) return FILE_PLACEHOLDER
  if (inside?.kind === "here")
    return `${inside.how.peeked.name} is on ${on} already`
  if (inside?.kind === "vouch")
    return `Trust ${inside.how.peeked.name} on ${on}?`
  return undefined
}
