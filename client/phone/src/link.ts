/**
 * The client's ports on the frame's link (ADR 0202, decisions 3 and 4):
 * what `sdk/contract` takes from where it runs (`runsOn`), each one call
 * of the native module over `platform/link`. Nothing of the protocol is
 * here: a socket carries text, and what a frame means is the `Engine`'s.
 */
import { base64url, bytesOf, type Runs, type Socket } from "@banda/contract"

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
  open: (socket: number, address: string) => void
  send: (socket: number, text: string) => void
  close: (socket: number) => void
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
  runs: Pick<
    Runs,
    "socket" | "verify" | "hmac" | "random" | "origin" | "version"
  >
  /** Why the last socket that ended before it opened did, in the link's
   * words: a relay that refuses the device, a machine that did not
   * answer. None once a socket opened after it. */
  why: () => string | undefined
}

/**
 * Starts the link and answers the client's ports on it. A socket's `url`
 * is a machine's address as `Native.machine` made it, which the link
 * alone reads.
 */
export function link(native: Native, origin = ORIGIN): Link {
  const key = native.start(origin)
  const sockets = new Map<number, (heard: Heard) => void>()
  let count = 0
  // Once a process, as the link is: nothing takes the listener away.
  native.addListener("onLink", (heard) => sockets.get(heard.socket)?.(heard))
  const text = new TextDecoder()
  let why: string | undefined

  const socket = (address: string): Socket => {
    const id = ++count
    let over = false
    let opened = false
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
        if (!over) native.send(id, frame)
      },
      close: () => {
        if (over) return
        native.close(id)
        end()
      },
    }
    sockets.set(id, (heard) => {
      if (heard.ev === "open") {
        opened = true
        why = undefined
        made.onopen?.()
      } else if (heard.ev === "text") made.onmessage?.({ data: heard.text })
      else {
        if (!opened) why = heard.why
        end()
      }
    })
    try {
      native.open(id, address)
    } catch (error) {
      // An address the link refuses is a socket that closed: its client
      // hears so once it has set its handlers.
      why = error instanceof Error ? error.message : String(error)
      queueMicrotask(end)
    }
    return made
  }

  return {
    key,
    sign: (message) => Promise.resolve().then(() => native.sign(message)),
    why: () => why,
    runs: {
      socket,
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
