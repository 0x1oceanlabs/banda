/**
 * The app's side of the bridge to the page it shows (ADR 0202, decisions
 * 3 to 6; `@banda/contract/phone` has what crosses). The page is a
 * second session of this device at the machine it paired with: it has no
 * key and no link, so it asks here for its place, its hello's signature
 * and its sockets, which are the link's own to that machine.
 *
 * Only the main document speaks here. The native view tells each load of
 * it with a new token (`loaded`), hands on a line of that document alone
 * (`heard`), and writes a line back only to the document whose token it
 * is given (`say`). A load ends what the document before it had open.
 */
import { bytesOf, helloTo, type Socket } from "@banda/contract"
import {
  type Asks,
  type PageAsks,
  pageSaid,
  type PageTells,
  type PhonePlace,
  type PhoneSays,
} from "@banda/contract/phone"

import type { Link } from "./link"
import type { Paired } from "./pairing"

/** The most sockets one document holds: the page opens one a machine. */
const SOCKETS = 4

/** The most deaths in a row of the page's renderer that the page is
 * loaded anew after: one more, and the Person is told and asked. */
const DEATHS = 3
/** A page that lived this long, in milliseconds, died of something new:
 * its death is the first of a row. */
const LIVED = 60_000

/** Whether a page whose renderer died is loaded anew. A page that dies
 * each time it loads would be loaded without end: `died` at the moment
 * `at` says no once `DEATHS` came each within `LIVED` of the one before,
 * until the Person asks again (`again`). */
export function deaths(): { died: (at: number) => boolean; again: () => void } {
  let row = 0
  let last = -Infinity
  return {
    died: (at) => {
      row = at - last > LIVED ? 1 : row + 1
      last = at
      return row < DEATHS
    },
    again: () => {
      row = 0
    },
  }
}

/** What the bridge does on the place that shows the page. */
export type Shows = {
  /** Writes `line` to the main document that carries `token`: the view
   * drops it where that document is gone. */
  say: (token: string, line: string) => void
  /** What the page says of its Pane (`PageTells`). */
  told: (tells: PageTells) => void
}

/** The bridge of one view of the page. */
export type Bridge = {
  /** A load of the main document began, which made `token` as it did:
   * the sockets and asks of the one before are ended first. */
  loaded: (token: string) => void
  /** A line of the main document. One that does not read, or carries
   * another token than this load's, is answered with nothing. */
  heard: (line: string) => void
  /** The page is gone (its renderer died, its screen closed): its
   * sockets end, and no line is written until the next load. */
  gone: () => void
}

/**
 * The bridge of a page at the machine of `paired`, over `link`. A socket
 * opens to that machine's address alone, and the device's key signs only
 * a hello to that machine's door from the link's origin.
 */
export function bridge(link: Link, paired: Paired, shows: Shows): Bridge {
  const place: PhonePlace = {
    url: paired.address,
    origin: link.runs.origin(),
    device: paired.device,
    hostKey: paired.hostKey,
  }
  /** The load now, and its sockets by the page's numbers. None before
   * the first load and after `gone`. */
  let now: { token: string; sockets: Map<number, Socket> } | undefined

  const end = () => {
    const was = now
    now = undefined
    // A socket closed here tells no one: its document is gone.
    for (const socket of was?.sockets.values() ?? []) {
      socket.onopen = socket.onmessage = socket.onclose = null
      socket.close()
    }
  }

  /** What the phone answers an ask with, or throws why not. */
  const answered = async (
    asked: PageAsks
  ): Promise<Asks[keyof Asks]["answer"]> => {
    switch (asked.says) {
      case "place":
        return place
      case "sign":
        if (!helloTo(asked.message, place.hostKey, place.origin))
          throw new Error(
            "This phone signs only its page's hello to its machine."
          )
        return link.sign(asked.message)
      case "verify":
        return link.runs.verify(
          bytesOf(asked.publicKey),
          bytesOf(asked.message),
          bytesOf(asked.sig)
        )
    }
  }

  const open = (
    load: NonNullable<typeof now>,
    say: (said: PhoneSays) => void,
    id: number,
    url: string
  ) => {
    // A number in use is the socket that has it: a second `open` of it
    // is dropped, and says nothing the page would take for the first's.
    if (load.sockets.has(id)) return
    // Another machine's address, or one socket too many: a socket that
    // closed.
    if (url !== place.url || load.sockets.size >= SOCKETS)
      return say({ says: "closed", socket: id })
    const socket = link.runs.socket(url)
    load.sockets.set(id, socket)
    socket.onopen = () => say({ says: "opened", socket: id })
    socket.onmessage = ({ data }) =>
      say({ says: "text", socket: id, text: String(data) })
    socket.onclose = () => {
      load.sockets.delete(id)
      say({ says: "closed", socket: id })
    }
  }

  return {
    loaded: (token) => {
      end()
      if (token) now = { token, sockets: new Map() }
    },
    gone: end,
    heard: (line) => {
      const load = now
      const said = load && pageSaid(line, load.token)
      if (!load || !said) return
      // Each line goes to the document that was there as it was asked.
      const say = (answer: PhoneSays) => {
        if (now === load) shows.say(load.token, JSON.stringify(answer))
      }
      switch (said.says) {
        case "open":
          return open(load, say, said.socket, said.url)
        case "send":
          return load.sockets.get(said.socket)?.send(said.text)
        case "close":
          // The page hears it closed, as it would of a socket of its own.
          return load.sockets.get(said.socket)?.close()
        case "title":
        case "opens":
          return shows.told(said)
        case "writes":
        case "sent":
        case "unsent":
        case "asking":
          // The message box's words (#4422, #4513): the frame has no box
          // yet, and tells the page nothing was written.
          return
        default: {
          const { id } = said
          answered(said).then(
            (ok) => say({ says: "answer", id, ok }),
            (error: unknown) =>
              say({
                says: "answer",
                id,
                refused: error instanceof Error ? error.message : String(error),
              })
          )
        }
      }
    },
  }
}
