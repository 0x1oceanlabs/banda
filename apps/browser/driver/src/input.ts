/**
 * What the Person does in a tab they watch (ADR 0132, decision 6, slice
 * 3): their pointer, wheel, keys, text and fingers, as their Pane heard
 * them over the page's picture, done in the page by CDP's `Input` domain
 * on the tab's own session. A place is in the page's CSS pixels, as a
 * frame's size is; `mods` are CDP's bits.
 *
 * Two things the Pane cannot see of the page are read from it here, by
 * an expression that only reads: whether its focus is where one types,
 * for a phone's keyboard, and the text selected in it, for the Person's
 * clipboard when they copy or cut.
 */
import { stat } from "node:fs/promises"
import { basename } from "node:path"
import {
  type Input,
  letterOf,
  type PointerShape,
} from "@banda/contract/browser"
import type { CDPSession } from "playwright-core"
import { type Fields, fieldsOf, invalid } from "./decode"
import { Refusal } from "./refusal"

/** The most a batch holds: its inputs, and its texts together. */
export const MOST = 256
export const TEXT = 64 * 1024
/** The most files a page's chooser is given, or dropped on it, at once. */
const FILES = 100
/** The most a copy carries. */
export const COPIED = 1024 * 1024

/** CDP's bits for the keys held. */
const ALT = 1
const CTRL = 2
const META = 4
const SHIFT = 8

/** The editing command of each chord, by its keys held and its letter. On
 * macOS a key sent over CDP runs none, as the Mac's menus do that: the
 * Person's edit chord, Ctrl as the device sends it (`keyOf`), takes its
 * own there (#2023). */
const EDITING: Record<string, string> = {
  [`${CTRL} a`]: "selectAll",
  [`${CTRL} c`]: "copy",
  [`${CTRL} x`]: "cut",
  [`${CTRL} z`]: "undo",
  [`${CTRL | SHIFT} z`]: "redo",
}

/** The letter of the key `input` is of, for its chord. */
const letterIn = (input: Pressed) =>
  letterOf({ ...input, shiftKey: (input.mods & SHIFT) !== 0 })
type Pressed = Pick<Extract<Input, { kind: "key" }>, "key" | "code" | "mods">

/** The editing command of the key `input` goes down with, on macOS: the
 * page hears the key as it came, and one that takes the key for its own,
 * as a terminal's Ctrl+C, runs no command. */
export const editing = (
  input: Pressed & Pick<Extract<Input, { kind: "key" }>, "what">
) =>
  input.what === "down"
    ? EDITING[`${input.mods} ${letterIn(input)}`]
    : undefined

const POINTER = {
  move: "mouseMoved",
  down: "mousePressed",
  up: "mouseReleased",
} as const
const TOUCH = {
  start: "touchStart",
  move: "touchMove",
  end: "touchEnd",
  cancel: "touchCancel",
} as const
const BUTTONS = ["none", "left", "middle", "right"] as const

/** The inputs `from` names, each checked: a batch of `MOST` at most,
 * with `TEXT` of text. */
export function inputsOf(from: Fields): Input[] {
  const { inputs } = from
  if (!Array.isArray(inputs)) throw invalid('"inputs" is not a list.')
  if (inputs.length > MOST) throw invalid(`A batch has ${MOST} inputs at most.`)
  let typed = 0
  return inputs.map((each: unknown): Input => {
    const input = fieldsOf(each)
    if (!input) throw invalid("An input is an object.")
    const number = (name: string): number => {
      const value = input[name]
      if (typeof value === "number" && Number.isFinite(value)) return value
      throw invalid(`An input's "${name}" is not a number.`)
    }
    /** A count up to `most`, which `what` says. */
    const count = (name: string, most: number, what: string): number => {
      const value = number(name)
      if (Number.isInteger(value) && value >= 0 && value <= most) return value
      throw invalid(`An input's "${name}" is not ${what}.`)
    }
    /** A count in a byte: the keys or buttons held, a click's number. */
    const byte = (name: string) => count(name, 255, "a count up to 255")
    /** `value`, a text, counted in the batch's; `what` names it. */
    const text = (value: unknown, what: string): string => {
      if (typeof value !== "string") throw invalid(`${what} is not a text.`)
      typed += value.length
      if (typed > TEXT)
        throw invalid(`A batch has ${TEXT / 1024} KB of text at most.`)
      return value
    }
    const string = (name: string) => text(input[name], `An input's "${name}"`)
    /** The machine's paths in `files`, for a chooser or a drop. */
    const paths = (): string[] => {
      const { files } = input
      if (!Array.isArray(files) || files.length > FILES)
        throw invalid(`An input's "files" are ${FILES} paths at most.`)
      return files.map((file: unknown) => text(file, "An input's file"))
    }
    const one = <A extends string>(name: string, of: readonly A[]): A => {
      const value = of.find((word) => word === input[name])
      if (value === undefined)
        throw invalid(`An input's "${name}" is not one of ${of.join(", ")}.`)
      return value
    }
    switch (input.kind) {
      case "pointer":
        return {
          kind: "pointer",
          what: one("what", ["move", "down", "up"]),
          x: number("x"),
          y: number("y"),
          button: one("button", BUTTONS),
          buttons: byte("buttons"),
          count: byte("count"),
          mods: byte("mods"),
        }
      case "wheel":
        return {
          kind: "wheel",
          x: number("x"),
          y: number("y"),
          dx: number("dx"),
          dy: number("dy"),
          mods: byte("mods"),
        }
      case "key":
        return {
          kind: "key",
          what: one("what", ["down", "up"]),
          key: string("key"),
          code: string("code"),
          mods: byte("mods"),
          repeat: input.repeat === true,
        }
      case "text":
        return { kind: "text", text: string("text") }
      case "draft": {
        const draft = string("text")
        /** A place in the draft, in its UTF-16 units. */
        const at = (name: string) =>
          count(name, draft.length, "a place in its text")
        const start = at("start")
        const end = at("end")
        if (end < start) throw invalid(`A draft's "end" is before its "start".`)
        return { kind: "draft", text: draft, start, end }
      }
      case "dialog":
        return {
          kind: "dialog",
          dialog: string("dialog"),
          accept: input.accept === true,
          text: input.text === undefined ? undefined : string("text"),
        }
      case "files":
        return { kind: "files", chooser: string("chooser"), files: paths() }
      case "drop": {
        const files = paths()
        if (!files.length) throw invalid("A drop has a file at least.")
        return { kind: "drop", x: number("x"), y: number("y"), files }
      }
      case "paste": {
        const files = paths()
        if (!files.length) throw invalid("A paste has a file at least.")
        return { kind: "paste", files }
      }
      case "touch": {
        const { points } = input
        if (!Array.isArray(points) || points.length > 10)
          throw invalid('A touch\'s "points" are ten fingers at most.')
        return {
          kind: "touch",
          what: one("what", ["start", "move", "end", "cancel"]),
          points: points.map((point: unknown) => {
            const { id, x, y } = fieldsOf(point) ?? {}
            const finite = (value: unknown): value is number =>
              typeof value === "number" && Number.isFinite(value)
            if (!finite(id) || !finite(x) || !finite(y))
              throw invalid('A touch\'s point is {"id", "x", "y"}.')
            return { id, x, y }
          }),
        }
      }
      default:
        throw invalid('An input\'s "kind" is not one the driver knows.')
    }
  })
}

/** The keys with a name, by Windows' code for each, which Chromium
 * takes a key by. */
const NAMED = new Map<string, number>([
  ["Backspace", 8],
  ["Tab", 9],
  ["Enter", 13],
  ["Shift", 16],
  ["Control", 17],
  ["Alt", 18],
  ["Pause", 19],
  ["CapsLock", 20],
  ["Escape", 27],
  [" ", 32],
  ["PageUp", 33],
  ["PageDown", 34],
  ["End", 35],
  ["Home", 36],
  ["ArrowLeft", 37],
  ["ArrowUp", 38],
  ["ArrowRight", 39],
  ["ArrowDown", 40],
  ["Insert", 45],
  ["Delete", 46],
  ["Meta", 91],
  ["ContextMenu", 93],
])
/** The keys of signs, by where each is on the keyboard. */
const SIGNS = new Map<string, number>([
  ["Semicolon", 186],
  ["Equal", 187],
  ["Comma", 188],
  ["Minus", 189],
  ["Period", 190],
  ["Slash", 191],
  ["Backquote", 192],
  ["BracketLeft", 219],
  ["Backslash", 220],
  ["BracketRight", 221],
  ["Quote", 222],
])

/** Windows' code for the key `input` is of; 0 for one it has none for,
 * which still types its text. */
export function keyCodeOf(input: Pressed): number {
  const { key, code } = input
  const named = NAMED.get(key)
  if (named !== undefined) return named
  const f = /^F(\d{1,2})$/.exec(key)
  if (f) return 111 + Number(f[1])
  // Where the key is says which it is, but for a Latin letter it types.
  const letter = letterIn(input) ?? /^Key([A-Z])$/.exec(code)?.[1]
  if (letter) return letter.toUpperCase().charCodeAt(0)
  const digit = /^(Digit|Numpad)(\d)$/.exec(code)
  if (digit) return (digit[1] === "Digit" ? 48 : 96) + Number(digit[2])
  const sign = SIGNS.get(code)
  if (sign !== undefined) return sign
  return /^\d$/.test(key) ? key.charCodeAt(0) : 0
}

/** The text a key types as it goes down: its own when it is one
 * character, and a new line's for Enter; none with Ctrl or Meta, which
 * make it a command. */
const typedBy = (key: string, mods: number): string | undefined => {
  if (mods & (CTRL | META)) return undefined
  if (key === "Enter") return "\r"
  return [...key].length === 1 ? key : undefined
}

/** Refuses unless each of `files` is a file this machine has, which may
 * be read: a page is given none that is not. */
export async function onMachine(files: readonly string[]): Promise<void> {
  const found = await Promise.all(
    files.map((path) => stat(path).catch(() => null))
  )
  for (const [at, one] of found.entries()) {
    const name = basename(files[at]!) || files[at]
    if (one?.isDirectory())
      throw new Refusal({
        code: "invalid",
        message: `${name} is a folder: a page takes files.`,
      })
    if (!one?.isFile())
      throw new Refusal({
        code: "not_found",
        message: `${name} is no file on this machine.`,
      })
  }
}

/** What answers what the page waits for: its dialog, or its file
 * chooser, which the tab's dialogs do (`held`). */
export type Answer = Extract<Input, { kind: "dialog" | "files" }>

/** Whether `input` answers what the page waits for. */
export const answers = (input: Input): input is Answer =>
  input.kind === "dialog" || input.kind === "files"

/** What the Person does in the page itself. */
export type InPage = Exclude<Input, Answer>

/** Does `input` in the page of `session`. Once `cut`, it gives the page no
 * file it has not yet (#5454). */
export function dispatch(
  session: CDPSession,
  input: InPage,
  cut?: AbortSignal
): Promise<unknown> {
  switch (input.kind) {
    case "pointer":
      return session.send("Input.dispatchMouseEvent", {
        type: POINTER[input.what],
        x: input.x,
        y: input.y,
        button: input.button,
        buttons: input.buttons,
        clickCount: input.count,
        modifiers: input.mods,
      })
    case "wheel":
      return session.send("Input.dispatchMouseEvent", {
        type: "mouseWheel",
        x: input.x,
        y: input.y,
        deltaX: input.dx,
        deltaY: input.dy,
        modifiers: input.mods,
      })
    case "key": {
      const command = process.platform === "darwin" ? editing(input) : undefined
      const text =
        input.what === "down" ? typedBy(input.key, input.mods) : undefined
      const code = keyCodeOf(input)
      return session.send("Input.dispatchKeyEvent", {
        type:
          input.what === "up"
            ? "keyUp"
            : text === undefined
              ? "rawKeyDown"
              : "keyDown",
        key: input.key,
        code: input.code,
        modifiers: input.mods,
        autoRepeat: input.repeat,
        windowsVirtualKeyCode: code,
        nativeVirtualKeyCode: code,
        ...(text !== undefined && { text, unmodifiedText: text }),
        ...(command && { commands: [command] }),
      })
    }
    case "text":
      return session.send("Input.insertText", { text: input.text })
    case "draft":
      return session.send("Input.imeSetComposition", {
        text: input.text,
        selectionStart: input.start,
        selectionEnd: input.end,
      })
    case "drop":
      return dropped(session, input, cut)
    case "paste":
      return pasted(session, input.files ?? [], cut)
    case "touch":
      return session.send("Input.dispatchTouchEvent", {
        type: TOUCH[input.what],
        touchPoints: input.points.map(({ id, x, y }) => ({ id, x, y })),
      })
  }
}

/** Drops the machine's files on the page at a place, as a drag from its
 * own system does: over it, then dropped, which the page hears as a
 * Person's (#3610). */
async function dropped(
  session: CDPSession,
  { x, y, files = [] }: Extract<Input, { kind: "drop" }>,
  cut?: AbortSignal
): Promise<void> {
  await onMachine(files)
  // As a system's drag of files offers them: to copy, link or move.
  const data = { items: [], files, dragOperationsMask: 1 | 2 | 16 }
  const drag = (type: "dragEnter" | "dragOver" | "drop" | "dragCancel") =>
    session.send("Input.dispatchDragEvent", { type, x, y, data })
  try {
    await drag("dragEnter")
    await drag("dragOver")
    cut?.throwIfAborted()
    await drag("drop")
  } catch (error) {
    // No drag is left open in the page: it ends as one called off.
    await drag("dragCancel").catch(() => {})
    throw error
  }
}

/** What a page that takes no file pasted says, as no event of the
 * Person's own can carry one there. */
export const UNPASTED =
  "This page took no pasted file. Drag the file onto it, or use its upload button."

/** Pastes the machine's files where the page's focus is (#3618). No CDP
 * call pastes files, so a page script's `paste` event carries them: a
 * field of its own takes them from the machine, as a chooser's does, and
 * the page took them if it read them or called off the paste's own work.
 * A focus in another site's frame is that frame's: the paste goes to the
 * frame's element in this page. */
async function pasted(
  session: CDPSession,
  files: string[],
  cut?: AbortSignal
): Promise<void> {
  await onMachine(files)
  const { result } = await session.send("Runtime.evaluate", {
    expression: `(() => {
      const field = document.createElement("input")
      field.type = "file"
      field.multiple = true
      field.hidden = true
      document.documentElement.append(field)
      return field
    })()`,
  })
  const objectId = result.objectId!
  try {
    await session.send("DOM.setFileInputFiles", { files, objectId })
    cut?.throwIfAborted()
    const { result: taken } = await session.send("Runtime.callFunctionOn", {
      objectId,
      returnByValue: true,
      functionDeclaration: `function () {
        const data = new DataTransfer()
        for (const file of this.files) data.items.add(file)
        let read = false
        for (const key of ["files", "items"]) {
          const real = Object.getOwnPropertyDescriptor(DataTransfer.prototype, key).get
          Object.defineProperty(data, key, {
            get: () => ((read = true), real.call(data)),
          })
        }
        ${FOCUSED}
        const paste = new ClipboardEvent("paste", {
          clipboardData: data,
          bubbles: true,
          cancelable: true,
          composed: true,
        })
        ;(at ?? document.body).dispatchEvent(paste)
        return paste.defaultPrevented || read
      }`,
    })
    if (taken.value !== true)
      throw new Refusal({ code: "conflict", message: UNPASTED })
  } finally {
    await session
      .send("Runtime.callFunctionOn", {
        objectId,
        functionDeclaration: "function () { this.remove() }",
      })
      .catch(() => {})
  }
}

/** Whether `input` copies or cuts: C or X going down with Ctrl or Meta,
 * and no Alt or Shift, with which it is another chord.
 * What is selected is read before it is done, as a cut takes it away. */
export const copies = (input: Input) =>
  input.kind === "key" &&
  input.what === "down" &&
  (input.mods & (CTRL | META)) !== 0 &&
  (input.mods & (ALT | SHIFT)) === 0 &&
  /^[cx]$/.test(letterIn(input) ?? "")

/** Whether `input` is what lets a page copy, as a browser's user
 * activation has it: a press or a lift, of a key, a button or a finger,
 * not a move or a wheel (#3544). */
export const activates = (input: Input) =>
  (input.kind === "key" && input.what === "down") ||
  (input.kind === "pointer" && input.what !== "move") ||
  (input.kind === "touch" && input.what === "end")

/** Where the Person's pointer is in the page after `input`, which
 * may change what is under it: the pointer's acts, or a wheel that
 * scrolls. */
export const pointsAt = (input: Input) =>
  input.kind === "pointer" || input.kind === "wheel"
    ? { x: input.x, y: input.y }
    : undefined

/** Whether `input` may move the page's focus. */
export const refocuses = (input: Input) =>
  input.kind === "key" ||
  input.kind === "text" ||
  input.kind === "drop" ||
  (input.kind === "pointer" && input.what === "up") ||
  (input.kind === "touch" && input.what === "end")

/** The element the page's focus is in, through its shadow trees and its
 * own frames; another site's frame keeps its own. */
const FOCUSED = `let at = document.activeElement
  for (;;) {
    let inner = null
    try { inner = at?.shadowRoot?.activeElement ?? at?.contentDocument?.activeElement } catch {}
    if (!inner) break
    at = inner
  }`

/** The kinds of an input one types text in. */
const TYPED = `["text", "search", "url", "tel", "email", "password", "number"]`

/** Whether the page's focus is where one types: an input of a text
 * kind, a textarea, or text one may edit. */
export const TYPING = `(() => {
  ${FOCUSED}
  if (!at || at.disabled || at.readOnly) return false
  if (at.tagName === "TEXTAREA") return true
  if (at.tagName === "INPUT")
    return ${TYPED}.includes(at.type)
  return at.isContentEditable === true
})()`

/** The text selected in the page, or in the field its focus is in; a
 * password's is not said. */
export const SELECTED = `(() => {
  ${FOCUSED}
  let text = ""
  if (at && (at.tagName === "TEXTAREA" || at.tagName === "INPUT")) {
    try {
      const { selectionStart: from, selectionEnd: to } = at
      if (at.type !== "password" && from !== null && to !== null) text = at.value.slice(from, to)
    } catch {}
  } else text = String(at?.ownerDocument?.getSelection() ?? getSelection() ?? "")
  return text.slice(0, ${COPIED})
})()`

/** Over once the page told of the copy or cut it just answered itself, as
 * `COPIES` hears it. */
export const ANSWERED = "new Promise((done) => setTimeout(done))"

/** What a page hands its copies to, as the driver binds it in each. */
export const COPYING = "bandaCopied"

/** The script before each page's own: what the page copies itself, by
 * `navigator.clipboard`, by `execCommand("copy")` (its copy event's text,
 * or else the selection) or by the event of a Person's copy or cut that
 * it answers itself, as an editor does (#5734), goes to the driver from a
 * frame the act activated (#3544). */
export const COPIES = `(() => {
  const tell = (text) => {
    const to = globalThis.${COPYING}
    if (typeof to === "function" && text && navigator.userActivation?.isActive !== false)
      void to(String(text).slice(0, ${COPIED}))
  }
  const clipboard = globalThis.navigator?.clipboard
  if (clipboard) {
    clipboard.writeText = async (text) => tell(text)
    clipboard.write = async (items) => {
      for (const item of items ?? [])
        if (item?.types?.includes("text/plain"))
          return tell(await (await item.getType("text/plain")).text())
    }
  }
  // What the page's own answer to the last copy or cut event set.
  let answer
  let commanded = false
  const exec = Document.prototype.execCommand
  Document.prototype.execCommand = function (command, ...rest) {
    if (String(command).toLowerCase() !== "copy")
      return exec.call(this, command, ...rest)
    answer = undefined
    commanded = true
    try {
      exec.call(this, command, ...rest)
    } finally {
      commanded = false
    }
    tell(answer?.text ?? ${SELECTED})
    return true
  }
  const answered = (event) => {
    const data = event.clipboardData
    if (!event.isTrusted || !data) return
    const own = (answer = {})
    data.setData = (type, text) => {
      if (/^text(\\/plain)?$/i.test(type)) own.text = String(text)
      return DataTransfer.prototype.setData.call(data, type, text)
    }
    // Once the page's every listener had it.
    if (!commanded) setTimeout(() => event.defaultPrevented && tell(own.text))
  }
  for (const kind of ["copy", "cut"]) addEventListener(kind, answered, true)
})()`

/** The shapes of the pointer a page may ask for (#2023). */
const SHAPES = {
  default: true,
  "context-menu": true,
  help: true,
  pointer: true,
  progress: true,
  wait: true,
  cell: true,
  crosshair: true,
  text: true,
  "vertical-text": true,
  alias: true,
  copy: true,
  move: true,
  "no-drop": true,
  "not-allowed": true,
  grab: true,
  grabbing: true,
  "all-scroll": true,
  "col-resize": true,
  "row-resize": true,
  "n-resize": true,
  "e-resize": true,
  "s-resize": true,
  "w-resize": true,
  "ne-resize": true,
  "nw-resize": true,
  "se-resize": true,
  "sw-resize": true,
  "ew-resize": true,
  "ns-resize": true,
  "nesw-resize": true,
  "nwse-resize": true,
  "zoom-in": true,
  "zoom-out": true,
} satisfies Record<PointerShape, true>

/** `word` as a shape of the pointer: the arrow for any not on the list. */
export const shapeOf = (word: string): PointerShape =>
  Object.hasOwn(SHAPES, word) ? (word as PointerShape) : "default"

/** The word of the pointer's shape the page asks for at `x`, `y`, as
 * Chromium draws it: the element there, through its shadow trees and its
 * own frames, says it in CSS; `auto` is the text cursor over text one may
 * select or a field one types in, the arrow elsewhere; a picture's last
 * fallback is its word. */
export const shapeAt = (x: number, y: number) => `(() => {
  let doc = document, x = ${x}, y = ${y}, at = null, roots = []
  for (;;) {
    at = doc.elementFromPoint(x, y)
    roots = []
    while (at?.shadowRoot) {
      const inner = at.shadowRoot.elementFromPoint(x, y)
      if (!inner || inner === at) break
      roots.push(at.shadowRoot)
      at = inner
    }
    let inner = null
    try { inner = at?.contentDocument } catch {}
    if (!inner) break
    const box = at.getBoundingClientRect()
    const frame = getComputedStyle(at)
    x -= box.left + at.clientLeft + parseFloat(frame.paddingLeft)
    y -= box.top + at.clientTop + parseFloat(frame.paddingTop)
    doc = inner
  }
  if (!at) return "default"
  const style = at.ownerDocument.defaultView.getComputedStyle(at)
  const word = style.cursor.split(",").at(-1).trim().replace(/^-webkit-/, "")
  if (word !== "auto") return word
  if (at.disabled) return "default"
  if (at.tagName === "TEXTAREA" || at.isContentEditable) return "text"
  if (at.tagName === "INPUT")
    return ${TYPED}.includes(at.type) ? "text" : "default"
  if (style.userSelect === "none" || at.closest("button, select")) return "default"
  // Into the shadow trees passed on the way, where the browser has it.
  const position = doc.caretPositionFromPoint?.(x, y, { shadowRoots: roots })
  const range = position ? null : doc.caretRangeFromPoint?.(x, y)
  const text = position?.offsetNode ?? range?.startContainer
  const offset = position?.offset ?? range?.startOffset ?? 0
  if (text?.nodeType !== Node.TEXT_NODE) return "default"
  const one = doc.createRange()
  for (const from of [offset - 1, offset]) {
    if (from < 0 || from >= text.length) continue
    one.setStart(text, from)
    one.setEnd(text, from + 1)
    for (const box of one.getClientRects())
      if (x >= box.left && x <= box.right && y >= box.top && y <= box.bottom) return "text"
  }
  return "default"
})()`
