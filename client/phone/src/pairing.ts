/**
 * How the phone pairs with a machine and keeps the pairing (ADR 0124,
 * decision 6; ADR 0152): an invitation's link names the relay, the
 * machine's host key and what lets one device in. Asking at the door is
 * `sdk/contract`'s `ask`; this only reads the link and keeps the answer.
 */
import { askAtDoor, type Asking, doorIn } from "@banda/contract"

import type { Drafts } from "./drafts"
import { addressOf, admission } from "./hosts"
import { type Link, type Native, refused } from "./link"

export type { Asking }

/** The machine this phone is paired with, and the device it is there. */
export type Paired = {
  device: string
  hostKey: string
  /** The machine's address, as the link made it. */
  address: string
  /** Only a pairing from before Pair again owns the old drafts file. */
  scoped?: true
}

/** A machine and who it admitted. Another invitation on the same
 * machine can belong to a different Person. */
export const owner = (paired: Paired): string =>
  admission({ host_key: paired.hostKey, device: paired.device })

const KEPT = "paired.json"
const text = (value: unknown): value is string =>
  typeof value === "string" && value !== ""

/** The pairing kept from before, if it reads. */
export function kept(native: Native): Paired | undefined {
  try {
    const { device, hostKey, address, scoped } = JSON.parse(
      native.read(KEPT) ?? "null"
    ) as Partial<Paired>
    return text(device) && text(hostKey) && text(address)
      ? { device, hostKey, address, ...(scoped === true && { scoped }) }
      : undefined
  } catch {
    return undefined
  }
}

/** An invitation's link, `<relay>/#<host key>.<secret>`, as every client
 * reads a door's (`doorIn`): `"cut"` for one cut short, none for a text
 * that is no invitation. */
export function invitation(link: string) {
  const door = doorIn(link)
  if (door === "cut") return door
  return door?.invited ? { relay: door.door, invited: door.invited } : undefined
}

/**
 * Pairs by the invitation `text` holds, under the name the machine shows
 * this phone by. `heard` gets the state and relay origin. The last state
 * is `paired`, `refused` or `lost`. A pairing is kept before it is told.
 * Returns how to stop the asking, or, where none was asked, `"cut"` for a link
 * that does not read, cut short or mistyped, and nothing for a text that
 * is no invitation. What fails for another reason than the link's text
 * is thrown, for the screen to say as it is.
 */
export function pair(
  native: Native,
  link: Link,
  text: string,
  name: string,
  heard: (asking: Asking, relay: string, paired?: Paired) => void,
  previous?: Drafts
): (() => void) | "cut" | undefined {
  const read = invitation(text)
  if (!read || read === "cut") return read
  let address: string
  try {
    address = addressOf(native, read.invited.hostKey, read.relay)
  } catch (error) {
    // The crate's refusal is a key that is no key, or a relay's address
    // that does not read: a link of an invitation's shape with a wrong
    // character in it (#4345). Anything else is not the link's fault.
    if (!refused(error)) throw error
    return "cut"
  }
  // The old pairing stays until its replacement has been proved and
  // kept. Prepare its drafts before spending a new invitation.
  previous?.save()
  return askAtDoor(
    link.invited(address, read.invited.secret),
    { key: link.key, sign: link.sign, name, kind: "phone" },
    (asking) => {
      if (asking.state !== "paired") return heard(asking, read.relay)
      const paired: Paired = {
        device: asking.device,
        hostKey: asking.hostKey,
        address,
        scoped: true,
      }
      try {
        // A message can have come back unsent while the door answered.
        previous?.save()
        native.write(KEPT, JSON.stringify(paired))
      } catch {
        // The machine let us in but this phone could not keep the
        // answer. Stay on Pair with the old pairing still intact.
        return heard(asking, read.relay)
      }
      heard(asking, read.relay, paired)
    },
    read.invited
  )
}

/** Each opening of the camera has its own identity, even after Cancel
 * and a return. A queued frame cannot replace a choice already made. */
export type Entry =
  | "start"
  | "paste"
  | "invalid"
  | { camera: true }
  | { text: string; relay: string }

export function scanned(
  current: Entry,
  visit: { camera: true },
  text: string
): Entry {
  if (current !== visit) return current
  const read = invitation(text)
  // Only a complete HTTPS link as issued, without credentials, extra
  // whitespace or a hidden path. A test relay can still be pasted.
  if (
    !read ||
    read === "cut" ||
    !read.relay.startsWith("https://") ||
    text !== `${read.relay}/#${read.invited.hostKey}.${read.invited.secret}`
  )
    return "invalid"
  return { text, relay: read.relay }
}
