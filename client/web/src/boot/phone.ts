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
 * pairs never. A file's bytes have no address on the phone yet: the
 * page shows what it shows with none.
 */
import type { Address, DoorKey, ProjectId, Socket } from "@banda/contract"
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

/** Takes one line of the app's: an answer, or what a socket heard. A
 * line that does not read whole is nothing. */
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

/** What the one Pane says to the app, in the phone's app: its title, and
 * a Pane it would open. What it would write waits for the phone's
 * message box. None elsewhere. */
export const phoneSays = app && {
  title: (title: string) => tell({ says: "title", title }),
  opens: (project: ProjectId, pane: Opened) =>
    tell({ says: "opens", project, pane }),
}

// The app's lines come to the page from its first script on.
if (app) app.hears = heard
