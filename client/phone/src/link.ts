/**
 * The client's ports on the frame's link (ADR 0202, decisions 3 and 4):
 * what `sdk/contract` takes from where it runs (`runsOn`), each one call
 * of the native module over `platform/link`. Nothing of the protocol is
 * here: a socket carries text, and what a frame means is the `Engine`'s.
 */
import { base64url, bytesOf, type Runs, type Socket } from "@banda/contract"

import { PAUSED } from "./losses"

/**
 * The origin the frame's sessions say at a door (ADR 0202, decision 5).
 * The page in the frame says the same one, or the machine reads the two
 * as two devices.
 */
export const ORIGIN = "banda-phone://app"

/** What a socket of the link hears, as the native module tells it. */
export type Heard =
  | { socket: number; ev: "open"; road: string }
  | { socket: number; ev: "text"; text: string }
  | { socket: number; ev: "closed"; why: string }

/** The link's native module (`modules/banda-link`), as the frame calls it. */
export type Native = {
  /** Starts the link with the device's seed, which it keeps and makes on
   * the first start; answers the device's public key, base64url. */
  start: (origin: string) => string
  /** A machine's address, opaque: its host key and the relay it is
   * reached through. */
  machine: (hostKey: string, relay: string) => string
  /** Opens the socket `socket` to `address`: what it hears comes as
   * `onLink`. */
  open: (socket: number, address: string, invitation: string | null) => void
  send: (socket: number, text: string) => void
  close: (socket: number) => void
  /** Closes every connection of the link, as the app goes behind: the
   * next `open` dials anew. It waits on the network a second at most. */
  pause: () => Promise<void>
  /** The device key's signature of `message`, base64url. */
  sign: (message: string) => string
  verify: (key: string, message: string, sig: string) => boolean
  /** HMAC-SHA-256, base64url in and out. */
  hmac: (secret: string, message: string) => string
  /** `length` random bytes, base64url. */
  random: (length: number) => string
  /** A text the app keeps by `name` in its own folder; none is null. */
  read: (name: string) => string | null
  write: (name: string, text: string) => void
  addListener: (
    event: "onLink",
    listener: (heard: Heard) => void
  ) => { remove: () => void }
}

/** The started link: the device's key, what signs for it, and the ports. */
export type Link = {
  /** The device's public key, base64url. */
  key: string
  sign: (message: string) => Promise<string>
  /** The pairing socket alone comes by an invitation (ADR 0214). */
  invited: (address: string, secret: string) => Socket
  runs: Pick<
    Runs,
    "socket" | "verify" | "hmac" | "random" | "origin" | "version"
  >
  /** Why the last socket that ended before it opened did, in the link's
   * words: a relay that refuses the device, a machine that did not
   * answer. None once a socket opened after it. */
  why: () => string | undefined
  /** The app is behind (ADR 0202, decision 7): every connection closes,
   * and from now on a socket asked of the link closes at once, so
   * neither the frame's session nor the page's dials while the system
   * may cut the network under it. */
  pause: () => Promise<void>
  /** The app is in front again: a socket asked of the link dials. */
  resume: () => void
}

/**
 * Starts the link and answers the client's ports on it. A socket's `url`
 * is a machine's address as `Native.machine` made it, which the link
 * alone reads.
 */
export function link(native: Native, origin = ORIGIN): Link {
  const key = native.start(origin)
  const sockets = new Map<number, (heard: Heard) => void>()
  /** How many pauses began: a socket knows by it whether one did while
   * it was the crate's. */
  let pauses = 0
  let count = 0
  // Once a process, as the link is: nothing takes the listener away.
  native.addListener("onLink", (heard) => sockets.get(heard.socket)?.(heard))
  const text = new TextDecoder()
  let why: string | undefined
  let paused = false
  /** The crate's pause while it is on its way. */
  let pausing: Promise<void> | undefined

  const socket = (
    address: string,
    invitation: string | null = null
  ): Socket => {
    const id = ++count
    let over = false
    let opened = false
    /** Whether the crate was asked for it: one it was not has nothing
     * there to send on or to close. */
    let asked = false
    /** The pauses there were as the crate was asked for it: one begun
     * since is what closed it before it opened, whenever the crate says. */
    let askedAt = 0
    const end = () => {
      if (over) return
      over = true
      sockets.delete(id)
      made.onclose?.()
    }
    const made: Socket = {
      onopen: null,
      onmessage: null,
      onclose: null,
      send: (frame) => {
        if (!over && asked) native.send(id, frame)
      },
      close: () => {
        if (over) return
        if (asked) native.close(id)
        end()
      },
    }
    sockets.set(id, (heard) => {
      if (heard.ev === "open") {
        // A dial the crate had not begun as the pause closed what it
        // had opens behind it: the phone has no link there.
        if (paused) {
          why = PAUSED
          native.close(id)
          return end()
        }
        opened = true
        why = undefined
        made.onopen?.()
      } else if (heard.ev === "text") made.onmessage?.({ data: heard.text })
      else {
        // What the pause closed mid-dial ended for the pause, whatever
        // the crate says of it, and whenever: the app may be back by then.
        if (!opened) why = paused || pauses !== askedAt ? PAUSED : heard.why
        end()
      }
    })
    const dial = (): void => {
      if (over) return
      // A pause still on its way closes what the crate has: a dial waits
      // it out, and the next one begun meanwhile, so none takes it.
      if (pausing) return void pausing.then(dial)
      try {
        // Behind, nothing is dialled: the socket closed, as one whose
        // address the link refuses.
        if (paused) throw new Error(PAUSED)
        native.open(id, address, invitation)
        asked = true
        askedAt = pauses
      } catch (error) {
        // Its client hears so once it has set its handlers.
        why = error instanceof Error ? error.message : String(error)
        queueMicrotask(end)
      }
    }
    dial()
    return made
  }

  return {
    key,
    sign: (message) => Promise.resolve().then(() => native.sign(message)),
    invited: socket,
    why: () => why,
    pause: async () => {
      if (paused) return
      paused = true
      pauses++
      const mine = (pausing = native.pause().catch(() => {
        // What the crate did not close ends with its idle time; nothing
        // new is dialled either way.
      }))
      await mine
      if (pausing === mine) pausing = undefined
    },
    resume: () => {
      paused = false
    },
    runs: {
      socket: (address) => socket(address),
      verify: (publicKey, message, sig) =>
        Promise.resolve().then(() =>
          native.verify(
            base64url(publicKey),
            text.decode(message),
            base64url(sig)
          )
        ),
      hmac: (secret, message) =>
        Promise.resolve().then(() =>
          bytesOf(native.hmac(base64url(secret), text.decode(message)))
        ),
      random: (length) => bytesOf(native.random(length)),
      origin: () => origin,
      // A build by hand has none (`Runs.version`); a release's build says
      // its own once the phone has releases.
      version: () => undefined,
    },
  }
}

/** Whether `error` is the link's own refusal of what it was given, as a
 * key that is no key or an address that does not read: the code the
 * native module gives the crate's failure, on both systems. */
export const refused = (error: unknown): boolean =>
  (error as { code?: unknown } | null)?.code === "ERR_LINK_FAILED"
