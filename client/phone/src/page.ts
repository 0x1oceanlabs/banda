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
import { boxSaid } from "./words"

/** The most sockets one document holds: the page opens one a machine. */
const SOCKETS = 4

/** How long the page has, in milliseconds, to say what became of what
 * the Person wrote: as long as the page gives an ask of its own. */
const SENDS_WITHIN = 15_000

/** What became of what the Person wrote: it went, or why not, in words
 * for them. */
export type Went = { sent: true } | { unsent: string }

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
  /** What the page says of its Pane: its title, a Pane it would open,
   * what it would put in the message box, whether a Question stands
   * open in it. */
  told: (tells: Told) => void
}

/** What of `PageTells` is the place's to show; the rest the bridge
 * answers by itself. */
export type Told = Extract<
  PageTells,
  { says: "title" | "opens" | "writes" | "asking" }
>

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
  /** Tells the document that is there now what the Person wrote in the
   * message box, and answers what became of it. The page sends it, as
   * its own composer would: the app asks the machine nothing itself.
   * Unsent where no document is there, where it goes before it says,
   * and where it says nothing in time. `route` is the one the box was
   * under, as the view has it: a page that shows another by then says
   * it unsent, so nothing goes to a Task it was not written for. */
  written: (text: string, route: string) => Promise<Went>
  /** How much of the page's top and bottom lies under the place's own
   * controls, in CSS pixels, rounded here: the page pads what scrolls by
   * them. Told to the document there now once it has spoken, to each
   * later one as it first speaks, and again only as it changes. */
  under: (top: number, bottom: number) => void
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
  let now:
    | {
        token: string
        sockets: Map<number, Socket>
        /** What was written and waits for the page's word, by its id. */
        written: Map<number, (went: Went) => void>
        count: number
        /** What was written before this document said anything: its
         * script may not listen yet, and the view drops a line no one
         * hears. None once it has spoken. */
        waits?: { id: number; line: string }[]
      }
    | undefined

  /** What lies under the place's controls, as last said: every document
   * is told it. */
  let lies: { top: number; bottom: number } | undefined
  const tellsUnder = (load: NonNullable<typeof now>) => {
    if (lies) shows.say(load.token, JSON.stringify({ says: "under", ...lies }))
  }

  const end = () => {
    const was = now
    now = undefined
    for (const went of was?.written.values() ?? [])
      went({ unsent: boxSaid.gone })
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
      if (token)
        now = {
          token,
          sockets: new Map(),
          written: new Map(),
          count: 0,
          waits: [],
        }
    },
    gone: end,
    written: (text, route) => {
      const load = now
      if (!load) return Promise.resolve({ unsent: boxSaid.noPage })
      const id = ++load.count
      return new Promise<Went>((resolve) => {
        const slow = setTimeout(
          // One that still waits for the document's first word was never
          // told: it did not go.
          () =>
            load.written.get(id)?.({
              unsent: load.waits ? boxSaid.noPage : boxSaid.slow,
            }),
          SENDS_WITHIN
        )
        load.written.set(id, (went) => {
          clearTimeout(slow)
          load.written.delete(id)
          resolve(went)
        })
        const line = JSON.stringify({
          says: "written",
          id,
          text,
          route: `#${route}`,
        } satisfies PhoneSays)
        if (load.waits) load.waits.push({ id, line })
        else shows.say(load.token, line)
      })
    },
    under: (top, bottom) => {
      const next = {
        top: Math.max(0, Math.round(top)),
        bottom: Math.max(0, Math.round(bottom)),
      }
      if (lies?.top === next.top && lies.bottom === next.bottom) return
      lies = next
      // A document that has not spoken is told as it does.
      if (now && !now.waits) tellsUnder(now)
    },
    heard: (line) => {
      const load = now
      const said = load && pageSaid(line, load.token)
      if (!load || !said) return
      // The document speaks, so it hears: what waited for it goes first.
      const waited = load.waits
      load.waits = undefined
      if (waited) tellsUnder(load)
      // But for what was given back to the box meanwhile, as unsent.
      for (const { id, line } of waited ?? [])
        if (load.written.has(id)) shows.say(load.token, line)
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
        case "writes":
        case "asking":
          return shows.told(said)
        case "sent":
          return load.written.get(said.id)?.({ sent: true })
        case "unsent":
          return load.written.get(said.id)?.({ unsent: boxSaid.not(said.why) })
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
