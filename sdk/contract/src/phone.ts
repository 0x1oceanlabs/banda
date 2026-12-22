/**
 * What the page and the phone's app say to each other across a WebView
 * (ADR 0202, decisions 3 to 6), written once for the two that will read
 * it: the page's boot for the phone, in `client/web`, and the app's
 * native side, `client/phone`. Each message is one line of JSON, told
 * by its `says`.
 *
 * The page asks and the phone answers, by the ask's `id`. A socket's
 * text, what the page says of its Pane and what the Person wrote in the
 * phone's message box are told and not answered.
 * Bytes go as base64url, as at the door. The bridge carries a socket's
 * text and reads none of it: it names no message and no method of the
 * protocol, and a test holds that (`test/phone.test.ts`).
 *
 * The ids of asks and the numbers of sockets are one document's: the
 * page counts them from the start at each load. So the phone writes a
 * new token for each load of the main document, and before it answers
 * that document it closes every socket of the one before and drops its
 * asks: a late line of an old document reaches no new one.
 *
 * What comes from the other side is not trusted on either: `pageSaid`
 * and `phoneSaid` answer a message that reads whole, given back with
 * only the fields it names, or nothing.
 */
import type { ProjectId } from "./generated/ProjectId"
import type { JsonValue } from "./generated/serde_json/JsonValue"
import { isKind, isProject } from "./one"

/** Where the page's engine is, and who the page is there: the machine
 * the phone paired with. The device's secret stays the phone's
 * (`sign`). */
export type PhonePlace = {
  /** The address the page opens its socket to: the phone's to read, as
   * its link dials. */
  url: string
  /** The origin the page says at the door, the one the phone's own
   * session says: a machine refuses a device's key at another (ADR
   * 0202, decision 5). Not the document's own. */
  origin: string
  /** The device the phone is at that machine. */
  device: string
  /** That machine's host key, as base64url. */
  hostKey: string
}

/**
 * What the page asks, and what the phone answers each with.
 *
 * - `place`: where its engine is (`PhonePlace`).
 * - `sign`: the device key's signature of `message`, as base64url. The
 *   phone signs only the door's hello (`helloMessage`) for the host key
 *   it paired with and the origin of its `PhonePlace`, and refuses the rest:
 *   the page never pairs.
 * - `verify`: a signature's check, as `Runs` says it with bytes as
 *   base64url. The page asks it only where the WebView's own
 *   `crypto.subtle` cannot answer: at an origin that is no secure
 *   context, or in a WebView with no Ed25519.
 *
 * The other two of `Runs` do not cross. `random` is asked in code that cannot
 * wait, and every WebView has `crypto.getRandomValues`; `hmac` proves
 * an invitation, and the page never pairs.
 */
export type Asks = {
  place: { given: object; answer: PhonePlace }
  sign: { given: { message: string }; answer: string }
  verify: {
    given: { publicKey: string; message: string; sig: string }
    answer: boolean
  }
}

/** An ask of the page: the phone answers it once, by its `id`. */
export type PageAsks = {
  [A in keyof Asks]: { says: A; id: number } & Asks[A]["given"]
}[keyof Asks]

/**
 * A socket of the page's, by the number the page gave it: the phone
 * opens one of its link's to `url` and carries text both ways. Told,
 * not answered: the phone says what it heard (`PhoneHeard`). A socket
 * the phone will not open, as one to a `url` other than the one
 * its `PhonePlace` names, the page hears `closed` for, as for one that ended,
 * so it never waits for a socket without end.
 */
export type PageSocket =
  | { says: "open"; socket: number; url: string }
  | { says: "send"; socket: number; text: string }
  | { says: "close"; socket: number }

/**
 * What the one Pane says to the place that shows it, as `Said` of
 * `client/web/src/one` has it. Told, not answered.
 *
 * What addresses a Pane carries its route. A late line for the Task
 * must never fill a side chat's box or replace its title (#5039). The
 * answers to a send are instead matched by `id`, even after Back.
 *
 * - `title`: its title.
 * - `opens`: a Pane it would open, which the phone does what it will
 *   with.
 * - `writes`: what it would put in its composer (`Said.writes`), which
 *   on the phone is the app's message box: `text`, as a quotation where
 *   `quote` is there.
 * - `sent`, `unsent`: what became of what the Person wrote in that box,
 *   by the `id` the phone told it with (`PhoneTells`). The page sends
 *   it as its own composer would, and says `unsent` with `why`, in
 *   words for a Person, for one it cannot send: the phone's box says
 *   them, and the page draws them nowhere else.
 * - `asking`: whether a Question stands open in the Pane, whose form is
 *   the page's (ADR 0202, decision 2): while one does, the phone gives
 *   its message box's place to it. Told as it changes, and by a Pane
 *   that begins with one open.
 */
export type PageTells =
  | { says: "title"; route: string; title: string }
  | {
      says: "opens"
      route: string
      project: ProjectId
      pane: { kind: string; args: { [key: string]: JsonValue } }
    }
  | { says: "writes"; route: string; text: string; quote?: true }
  | { says: "sent"; id: number }
  | { says: "unsent"; id: number; why: string }
  | { says: "asking"; route: string; open: boolean }

/** A message of the page. */
export type PageSays = PageAsks | PageSocket | PageTells

/** A message of the page as it crosses: with the token the phone wrote
 * into the main document, without which the phone answers nothing (ADR
 * 0202, decision 6). */
export type FromPage = PageSays & { token: string }

/** The phone's answer to the ask `id`: what it asked for, or why not,
 * in words for a Person. The page knows which ask the `id` was, and so
 * which of the answers to expect. */
export type PhoneAnswers =
  | { says: "answer"; id: number; ok: Asks[keyof Asks]["answer"] }
  | { says: "answer"; id: number; refused: string }

/** What the phone heard on a socket of the page's: it opened, text, or
 * it ended. Told, not answered. */
export type PhoneHeard =
  | { says: "opened"; socket: number }
  | { says: "text"; socket: number; text: string }
  | { says: "closed"; socket: number }

/**
 * What the phone tells the page unasked: `written`, what the Person
 * wrote in the phone's message box and sent, by an `id` the phone
 * counts in the document it tells. It goes to the main document that
 * is there now and no other, and that page says once what became of it
 * (`sent` or `unsent` of `PageTells`); the phone takes one that is
 * never told of as unsent.
 *
 * `route` is the route the phone gave the page for the Pane the box is
 * under, as `oneRoute` writes it (`@banda/contract/one`). One page shows
 * one Task after another, so a `written` on its way as the route
 * changes names the Task it was written for: a page that shows another
 * route says it `unsent`, and sends it nowhere.
 *
 * `under`: how much of the page's top and bottom lies under the phone's
 * own controls, in whole CSS pixels: its bar, its message box, the keyboard.
 * The page pads what scrolls by them, so its content passes under the
 * controls and its first and last lines clear them. Told again as they
 * change (a turn of the phone, the keyboard, the box growing); a page
 * told nothing is under nothing.
 */
export type PhoneTells =
  | { says: "written"; id: number; text: string; route: string }
  | { says: "under"; top: number; bottom: number }

/** A message of the phone. */
export type PhoneSays = PhoneAnswers | PhoneHeard | PhoneTells

type Read = { [key: string]: unknown }

const text = (value: unknown): value is string => typeof value === "string"
const count = (value: unknown): value is number =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= 0
const table = (value: unknown): value is Read =>
  typeof value === "object" && value !== null && !Array.isArray(value)
/** `line` as JSON's object, or nothing. */
function read(line: string): Read | undefined {
  try {
    const value: unknown = JSON.parse(line)
    return table(value) ? value : undefined
  } catch {
    return undefined
  }
}

/** What reads as each of a message's fields. */
type Fields = { [field: string]: (value: unknown) => boolean }

/** `said` given back with only the fields that `fields` names, if each
 * reads as its own: another key is dropped, not refused. Nothing if a
 * named one does not read. */
function only(said: Read, fields: Fields): Read | undefined {
  const whole: Read = {}
  for (const [field, reads] of Object.entries(fields)) {
    if (!reads(said[field])) return undefined
    if (said[field] !== undefined) whole[field] = said[field]
  }
  return whole
}

/** What reads as a `PhonePlace`. */
const PLACE: Fields = { url: text, origin: text, device: text, hostKey: text }

/** What reads as each message of the page, by its `says`. */
const PAGE: { [Says in PageSays["says"]]: Fields } = {
  place: { id: count },
  sign: { id: count, message: text },
  verify: { id: count, publicKey: text, message: text, sig: text },
  open: { socket: count, url: text },
  send: { socket: count, text },
  close: { socket: count },
  title: { route: text, title: text },
  opens: {
    route: text,
    project: isProject,
    // What `JSON.parse` gave is JSON's, so a Pane's `args` are.
    pane: (pane) => table(pane) && isKind(pane.kind) && table(pane.args),
  },
  writes: {
    route: text,
    text,
    quote: (quote) => quote === undefined || quote === true,
  },
  sent: { id: count },
  unsent: { id: count, why: text },
  asking: { route: text, open: (open) => typeof open === "boolean" },
}

/** What reads as what the phone heard on a socket or tells unasked, by
 * its `says`. */
const PHONE: { [Says in (PhoneHeard | PhoneTells)["says"]]: Fields } = {
  opened: { socket: count },
  text: { socket: count, text },
  closed: { socket: count },
  written: { id: count, text, route: text },
  under: { top: count, bottom: count },
}

/** `said` as the message `messages` has by its `says`, or nothing. */
function told(said: Read, messages: { [says: string]: Fields }) {
  const says = said.says
  if (!text(says) || !Object.hasOwn(messages, says)) return undefined
  const whole = only(said, messages[says]!)
  return whole && { says, ...whole }
}

/**
 * What the page said in `line`, for the phone: a message that reads
 * whole and carries `token`, the one the phone wrote into the main
 * document, given back without it. Nothing for any other line, a nested
 * document's above all.
 */
export function pageSaid(line: string, token: string): PageSays | undefined {
  const said = read(line)
  if (!said || !token || said.token !== token) return undefined
  const whole = told(said, PAGE)
  if (whole?.says !== "opens") return whole as PageSays | undefined
  // A Pane's own keys only, as each message's.
  const pane = (whole as Read).pane as Read
  return {
    ...(whole as Read),
    pane: { kind: pane.kind, args: pane.args },
  } as PageSays
}

/** What the phone said in `line`, for the page: a message that reads
 * whole, with its own fields only, or nothing. An answer's `ok` is a
 * signature or bytes, a check's yes or no, or a `PhonePlace` whole. */
export function phoneSaid(line: string): PhoneSays | undefined {
  const said = read(line)
  if (!said) return undefined
  if (said.says !== "answer") return told(said, PHONE) as PhoneSays | undefined
  const { id, ok, refused } = said
  if (!count(id) || ("ok" in said && "refused" in said)) return undefined
  if (text(refused)) return { says: "answer", id, refused }
  if (text(ok) || typeof ok === "boolean") return { says: "answer", id, ok }
  const place = table(ok) ? only(ok, PLACE) : undefined
  return place && { says: "answer", id, ok: place as PhonePlace }
}
