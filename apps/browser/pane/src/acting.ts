/**
 * What the Person does over the picture of a machine's tab, as
 * `browser.input` takes it (ADR 0132, decision 6): a place in the Pane as
 * a place in the page, a press as the page's key, and the order the acts
 * go in. One call flies at a time; what happens meanwhile waits and goes
 * as the next, the moves between two other acts as one and the wheel's
 * turns summed, so a slow link gets fewer acts and never a backlog. Pure,
 * with the call handed in, so plain tests cover it.
 */
import {
  type Input,
  letterOf,
  type Point,
  type TouchPoint,
} from "@banda/contract/browser"
import type { Fit } from "./watching"

/** A held key's bit in an act's `mods`, as CDP has them. */
const ALT = 1
const CTRL = 2
const META = 4
const SHIFT = 8

/** The keys held with a press. */
type Held = Pick<KeyboardEvent, "altKey" | "ctrlKey" | "metaKey" | "shiftKey">

export function modsOf(held: Held): number {
  return (
    (held.altKey ? ALT : 0) |
    (held.ctrlKey ? CTRL : 0) |
    (held.metaKey ? META : 0) |
    (held.shiftKey ? SHIFT : 0)
  )
}

/**
 * Where `at`, a place in the box the picture is fitted into, is in the
 * page, in its CSS pixels: none in the bars beside the picture. `held`,
 * as while a button is down, a place outside is the page's nearest: a
 * drag that left the picture still ends in it.
 */
export function inPage(at: Point, fit: Fit, held = false): Point | null {
  const width = fit.width / fit.scale
  const height = fit.height / fit.scale
  const x = (at.x - fit.left) / fit.scale
  const y = (at.y - fit.top) / fit.scale
  const inside = x >= 0 && y >= 0 && x < width && y < height
  if (!inside && !held) return null
  return {
    x: Math.round(Math.min(Math.max(x, 0), width - 1)),
    y: Math.round(Math.min(Math.max(y, 0), height - 1)),
  }
}

type Button = Extract<Input, { kind: "pointer" }>["button"]

/** A pointer's button as an act names it, by DOM's number. */
export function buttonOf(button: number): Button {
  return button === 0
    ? "left"
    : button === 1
      ? "middle"
      : button === 2
        ? "right"
        : "none"
}

/** How long after a press the next one is a click more, and how far
 * from it, in the page's pixels. */
const AGAIN_MS = 500
const AGAIN_PX = 4

/**
 * Which click in a row a press is: the second of a double click is 2.
 * One of the same button, soon after the last and where it was, is one
 * more.
 */
export class Clicks {
  #last: { button: Button; at: Point; when: number; count: number } | null =
    null

  down(button: Button, at: Point, when: number): number {
    const last = this.#last
    const again =
      last !== null &&
      last.button === button &&
      when - last.when <= AGAIN_MS &&
      Math.abs(at.x - last.at.x) <= AGAIN_PX &&
      Math.abs(at.y - last.at.y) <= AGAIN_PX
    const count = again ? last.count + 1 : 1
    this.#last = { button, at, when, count }
    return count
  }

  /** The count of the press that a button's lift ends. */
  get count(): number {
    return this.#last?.count ?? 1
  }
}

/** The keys an Apple device edits with by ⌘, which a page on another
 * system's Chromium knows by Ctrl. */
const EDITS = new Set<string | undefined>(["a", "c", "x", "v", "z"])

/**
 * A press as the page's key. On an Apple device, `apple`, ⌘ with A, C,
 * X, V or Z goes as Ctrl: select all, copy, cut, paste and undo, where
 * the page runs.
 */
export function keyOf(
  press: Held & Pick<KeyboardEvent, "key" | "code" | "repeat">,
  what: "down" | "up",
  apple: boolean
): Extract<Input, { kind: "key" }> {
  let mods = modsOf(press)
  if (apple && press.metaKey && !press.ctrlKey && EDITS.has(letterOf(press)))
    mods = (mods & ~META) | CTRL
  return {
    kind: "key",
    what,
    key: press.key,
    code: press.code,
    mods,
    repeat: what === "down" && press.repeat,
  }
}

/** Whether a press pastes: Ctrl or ⌘ with V, or Shift with Insert. The
 * key is not sent: the device's clipboard goes as text. */
export function pastes(
  press: Held & Pick<KeyboardEvent, "key" | "code">
): boolean {
  if (press.altKey) return false
  if (press.code === "Insert") return press.shiftKey && !press.ctrlKey
  return letterOf(press) === "v" && (press.ctrlKey || press.metaKey)
}

/** A finger on the picture, as DOM's `Touch` says where. */
type Finger = { identifier: number; clientX: number; clientY: number }

/**
 * The fingers on the page after a touch, as `touch.points` wants them:
 * DOM's `touches`, those still down, so none once the last one lifted.
 * `corner` is where the picture's box is in the window.
 */
export function pointsOf(
  touches: ArrayLike<Finger>,
  corner: Point,
  fit: Fit
): TouchPoint[] {
  return Array.from(touches, (finger) => ({
    id: finger.identifier,
    ...inPage(
      { x: finger.clientX - corner.x, y: finger.clientY - corner.y },
      fit,
      true
    )!,
  }))
}

/** The most text one piece, and one call, carries: any of it is under
 * the engine's 64 KB, which it counts in UTF-8. */
const PIECE = 16_000
/** The most acts one call carries; the engine takes 256. */
const BATCH = 200

/** `text` as acts, a long paste in pieces a call can carry; none for no
 * text. */
export function textOf(text: string): Input[] {
  const pieces: Input[] = []
  for (let at = 0; at < text.length;) {
    let end = Math.min(at + PIECE, text.length)
    // Never between the two halves of one character.
    const last = text.charCodeAt(end - 1)
    if (end < text.length && last >= 0xd800 && last <= 0xdbff) end -= 1
    pieces.push({ kind: "text", text: text.slice(at, end) })
    at = end
  }
  return pieces
}

const sameFingers = (a: TouchPoint[], b: TouchPoint[]) =>
  a.length === b.length && a.every((one, i) => one.id === b[i]!.id)

/** `next` and the act that waits last, `last`, as one act; none when
 * they are two: only a move after a move, with the same buttons held,
 * and a turn of the wheel after one. A press or a lift is never taken
 * into another. */
function merged(last: Input, next: Input): Input | null {
  if (last.kind === "pointer" && next.kind === "pointer")
    return last.what === "move" &&
      next.what === "move" &&
      last.buttons === next.buttons &&
      last.mods === next.mods
      ? next
      : null
  if (last.kind === "wheel" && next.kind === "wheel")
    return last.mods === next.mods
      ? { ...next, dx: last.dx + next.dx, dy: last.dy + next.dy }
      : null
  // An input method's draft is the last one, and the text composed
  // takes its place in the page.
  if (last.kind === "draft" && (next.kind === "draft" || next.kind === "text"))
    return next
  if (last.kind === "touch" && next.kind === "touch")
    return last.what === "move" &&
      next.what === "move" &&
      sameFingers(last.points, next.points)
      ? next
      : null
  return null
}

/**
 * The Person's acts on their way to one tab, in order. `send` is one
 * `browser.input`; a call that fails loses its acts, and the next still
 * goes: the page's picture says what reached it.
 */
export class Acts {
  #send: (inputs: Input[]) => Promise<unknown>
  #waiting: Input[] = []
  #flying = false

  constructor(send: (inputs: Input[]) => Promise<unknown>) {
    this.#send = send
  }

  did(...inputs: Input[]): void {
    for (const input of inputs) {
      const last = this.#waiting.at(-1)
      const one = last && merged(last, input)
      if (one) this.#waiting[this.#waiting.length - 1] = one
      else this.#waiting.push(input)
    }
    this.#go()
  }

  /** Forgets what waits, as the tab's watch ends. */
  drop(): void {
    this.#waiting = []
  }

  #go(): void {
    if (this.#flying || !this.#waiting.length) return
    // One call carries a piece's worth of text at most, and a draft
    // goes alone: a machine older than drafts refuses only it.
    let count = 0
    let text = 0
    for (const input of this.#waiting) {
      const more = input.kind === "text" ? input.text.length : 0
      if (input.kind === "draft") {
        count ||= 1
        break
      }
      if (count === BATCH || (text > 0 && text + more > PIECE)) break
      text += more
      count += 1
    }
    const batch = this.#waiting.splice(0, count)
    this.#flying = true
    void this.#send(batch)
      .catch(() => {})
      .then(() => {
        this.#flying = false
        this.#go()
      })
  }
}
