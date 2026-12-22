/**
 * The phone's app, as the page reaches it across the WebView it draws in
 * (ADR 0202, decisions 3, 5 and 6; #4354): the third place a page runs,
 * beside the desktop's window and a browser's tab. The app puts its
 * bridge in the main document before any script, as `bandaPhone`, and in
 * no nested one: what crosses it is `@banda/contract/phone`'s, one line of
 * JSON each way, and nothing else of the page names it.
 *
 * The app paired with the machine, and holds the device's secret: the
 * page asks where its engine is (`place`), signs its `hello` by asking
 * the app (`sign`), and opens its sockets through the app's link. It
 * pairs never. What the Person writes in the app's box the page sends as
 * the Thread's composer would, and says what became of it (#4422). A
 * file's bytes have no address on the phone yet: the page shows what it
 * shows with none.
 */
import type { Address, DoorKey, ProjectId, Socket } from "@banda/contract"
import { NOT_SENT, type Sent, type Written } from "@banda/ui/pane"
import { base64url, runsOn } from "@banda/contract"
import {
  type Asks,
  type PageSays,
  type PhonePlace,
  phoneSaid,
} from "@banda/contract/phone"

/** The app's bridge, as it puts it in the main document. */
type Bridge = {
  /** The main document's token, new at each load: a line without it the
   * app answers nothing. */
  token: string
  /** Says one line to the app. */
  say: (line: string) => void
  /** Takes one line of the app's, as the page sets it. */
  hears: ((line: string) => void) | null
}

/** The app's bridge, where the page runs in the phone's app: there
 * before any script of the main document, and for its whole life. */
const app = (globalThis as { bandaPhone?: Bridge }).bandaPhone

/** How long the app has to answer an ask, in ms: one it leaves
 * unanswered, as its link restarts, fails then, so the engine drops the
 * connection and tries again. */
export const ANSWER_IN = 15_000

/** What an answer to each ask is, by its kind: another fails the ask. */
const FITS: { [A in keyof Asks]: (ok: unknown) => boolean } = {
  place: (ok) => typeof ok === "object",
  sign: (ok) => typeof ok === "string",
  verify: (ok) => typeof ok === "boolean",
}

/** The asks the app has not answered yet, by their `id`. */
const waiting = new Map<
  number,
  {
    says: keyof Asks
    ok: (answer: unknown) => void
    no: (error: Error) => void
  }
>()
/** The page's sockets the app carries, by their number. */
const sockets = new Map<number, Socket>()
/** The next ask's `id` and the next socket's number: this document's. */
let asks = 0
let numbers = 0

/** Says `said` to the app, with the document's token. */
function tell(said: PageSays) {
  app?.say(JSON.stringify({ ...said, token: app.token }))
}

/** Asks the app `says`, given `given`: its answer, or why not. */
function ask<A extends keyof Asks>(
  says: A,
  given: Asks[A]["given"]
): Promise<Asks[A]["answer"]> {
  const id = asks++
  return new Promise((ok, no) => {
    const late = setTimeout(() => {
      waiting.delete(id)
      no(new Error("The phone did not answer."))
    }, ANSWER_IN)
    waiting.set(id, {
      says,
      ok: (answer) => (clearTimeout(late), ok(answer as Asks[A]["answer"])),
      no: (error) => (clearTimeout(late), no(error)),
    })
    tell({ ...given, says, id } as PageSays)
  })
}

/** The one Pane's send, once its Thread took the app's box: what the
 * Person wrote there goes to it. */
let box: { route: string; send: (text: string) => Promise<Sent> } | undefined

/** Why a message written in the app's box did not go where no Thread
 * took the box in time. */
const NO_BOX = "This page takes no message yet."
/** Why one written for another Task than the page shows now did not go:
 * the app's route changed while it was on its way (#4452). */
const ANOTHER = "This message was for another Task."
/** How long a message written before the Thread took the box waits for
 * it, in ms, as the page loads its Thread: under the app's 15 s. */
export const TAKES_IN = 10_000
/** What was written before a Thread took the box, sent once one does. */
const early = new Set<() => Promise<void>>()

/** One sender per route, even if the Thread hands over the box again
 * while a send is pending. A message still waiting keeps its deadline. */
const taking = new Set<string>()
async function takeEarly(route: string) {
  if (taking.has(route)) return
  taking.add(route)
  try {
    for (const next of early) {
      if (box?.route !== route || route !== location.hash) break
      await next()
    }
  } finally {
    taking.delete(route)
  }
}

/** Sends what the Person wrote in the app's box, `id`, under `route`,
 * by the Pane's send, and says once what became of it. One written
 * before a Thread took the box waits for it a while (`TAKES_IN`); one
 * written under another route than the page shows goes nowhere. */
async function written(id: number, text: string, route: string) {
  if (route !== location.hash) return tell({ says: "unsent", id, why: ANOTHER })
  // The new route may be in the address while the old Thread still owns
  // the box, or the new one still waits for the machine's first Account.
  if (box?.route !== route) {
    const late = setTimeout(() => {
      if (early.delete(now)) tell({ says: "unsent", id, why: NO_BOX })
    }, TAKES_IN)
    const now = async () => {
      // Another message ahead of this one may have taken all its time.
      if (!early.delete(now)) return
      clearTimeout(late)
      return written(id, text, route)
    }
    early.add(now)
    return
  }
  const sent: Sent = await box.send(text).catch(() => NOT_SENT)
  tell(
    "sent" in sent
      ? { says: "sent", id }
      : { says: "unsent", id, why: sent.unsent }
  )
}

/** How much of the page's top and bottom lies under the app's own
 * controls (#4512), for what the page draws: a Thread's messages scroll
 * under the top, and its foot clears the bottom. */
function under(top: number, bottom: number) {
  const root = document.documentElement.style
  root.setProperty("--under-top", `${top}px`)
  root.setProperty("--under-bottom", `${bottom}px`)
}

/** Takes one line of the app's: an answer, what a socket heard, or what
 * the Person wrote in its box. A line that does not read whole is
 * nothing. */
function heard(line: string) {
  const said = phoneSaid(line)
  if (!said) return
  if (said.says === "answer") {
    const asked = waiting.get(said.id)
    if (!asked) return
    waiting.delete(said.id)
    if ("refused" in said) asked.no(new Error(said.refused))
    else if (FITS[asked.says](said.ok)) asked.ok(said.ok)
    else asked.no(new Error(`The phone answered ${asked.says} otherwise.`))
    return
  }
  if (said.says === "written")
    return void written(said.id, said.text, said.route)
  if (said.says === "under") return under(said.top, said.bottom)
  const socket = sockets.get(said.socket)
  if (said.says === "opened") socket?.onopen?.()
  else if (said.says === "text") socket?.onmessage?.({ data: said.text })
  else {
    sockets.delete(said.socket)
    socket?.onclose?.()
  }
}

/** A socket to `url`, carried by the app's link. One it will not open
 * hears `closed`, as one that ended. */
function socket(url: string): Socket {
  const number = numbers++
  const opened: Socket = {
    send: (text) => tell({ says: "send", socket: number, text }),
    close: () => {
      if (!sockets.delete(number)) return
      tell({ says: "close", socket: number })
      // Later, as a WebSocket says it.
      queueMicrotask(() => opened.onclose?.())
    },
    onopen: null,
    onmessage: null,
    onclose: null,
  }
  sockets.set(number, opened)
  tell({ says: "open", socket: number, url })
  return opened
}

/** Whether the WebView's own `crypto.subtle` checks an Ed25519
 * signature: not at an origin that is no secure context, nor in a
 * WebView with no Ed25519. Asked once: it does not change. */
let verifies: Promise<boolean> | undefined
const verifiesHere = () =>
  (verifies ??= crypto.subtle
    .importKey("raw", PROBE, "Ed25519", false, ["verify"])
    .then(
      () => true,
      () => false
    ))

/** An Ed25519 public key, RFC 8032's first: what the probe imports. */
const PROBE = new Uint8Array([
  0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9,
  0x64, 0x07, 0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02,
  0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
])

/** Where the page's engine is, as the app says it: asked once, as the
 * page's sockets, its origin at the door and its checks are said by it. */
let placed: Promise<PhonePlace> | undefined

/** Asks the app where the page's engine is, once, and says the rest of
 * what the page takes of where it runs before its first `Engine`. */
function place(): Promise<PhonePlace> {
  if (placed) return placed
  const made = (async () => {
    const [at, here] = await Promise.all([ask("place", {}), verifiesHere()])
    runsOn({
      socket,
      // The origin the app's own session says at the door, not the
      // document's: a machine refuses a device's key at another.
      origin: () => at.origin,
      ...(!here && {
        verify: (publicKey, message, sig) =>
          ask("verify", {
            publicKey: base64url(publicKey),
            message: base64url(message),
            sig: base64url(sig),
          }),
      }),
    })
    return at
  })()
  // One the app could not answer yet, as its link was not up, is asked
  // again at the engine's next try.
  made.catch(() => {
    if (placed === made) placed = undefined
  })
  placed = made
  return made
}

/** A Pane the one Pane would open, as the bridge carries it. */
type Opened = Extract<PageSays, { says: "opens" }>["pane"]

/** Why the phone's app reaches no other machine yet. */
const ON_PHONE = "The phone reaches only the machine it paired with."

/** Where this machine's engine listens, as the page connects to it: the
 * machine the app paired with, as the device it is there, with the app
 * signing the page's `hello`, as it holds the device's key. */
async function engine(): Promise<Address & { door: DoorKey }> {
  const { url, device, hostKey } = await place()
  const sign = (message: string) => ask("sign", { message })
  return { url, door: { device, hostKey, sign } }
}

/**
 * The device's parts the phone's app holds, where the page runs in it:
 * its engine is the machine the app paired with; a file's bytes have no
 * address yet; it reaches no other machine, and keeps none it is handed.
 * The rest are a browser's (`index.ts`). None elsewhere.
 */
export const phoneParts = app && {
  engine,
  bytes: () => null,
  hosts: {
    alone: true,
    here: undefined,
    hand: undefined,
    follow: () => () => {},
    engine: () => Promise.reject(new Error(ON_PHONE)),
  },
}

/** What the one Pane says to the app, in the phone's app: its title, a
 * Pane it would open, and what it would put in its composer, which is
 * the app's box; the box's messages it sends by the send its Thread
 * hands. None elsewhere. */
const forRoute = (route: string) => {
  // A late open or quote from the previous Thread has no place on this
  // one. The outcome of Send still goes back to its own box by id.
  const here = (said: PageSays) => {
    if (location.hash === route) tell(said)
  }
  return {
    title: (title: string) => here({ says: "title", route, title }),
    opens: (project: ProjectId, pane: Opened) =>
      here({ says: "opens", route, project, pane }),
    writes: {
      tabs: "front" as const,
      put: ({ text, quote }: Written) =>
        here({ says: "writes", route, text, ...(quote && { quote }) }),
      asking: (open: boolean) => here({ says: "asking", route, open }),
      takes: (send: (text: string) => Promise<Sent>) => {
        if (route !== location.hash) return () => {}
        const taken = (box = { route, send })
        void takeEarly(route)
        return () => {
          if (box === taken) box = undefined
        }
      },
    },
  }
}

export const phoneSays = app && forRoute

// The app's lines come to the page from its first script on.
if (app) app.hears = heard
