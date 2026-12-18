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
  // This device's part failing leaves the phrase, as no key does.
  const key = await fileKey(keys).catch(() => undefined)
  return key === undefined ? {} : { key }
}

/** What a step of a restore says over its rows, on the machine `on`. */
export function restoreLine(
  inside: Branch | undefined,
  on: string
): string | undefined {
  if (inside?.kind === "phrase")
    return "This device's key does not open this file: it was sealed before this device said its key, or to other devices alone. Open it with the recovery phrase, or back the Project up again once Banda opened here."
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
  if (endingIn(inside)) return "Path to a Project's .banda file"
  if (inside?.kind === "here")
    return `${inside.how.peeked.name} is on ${on} already`
  if (inside?.kind === "vouch")
    return `Trust ${inside.how.peeked.name} on ${on}?`
  return undefined
}
