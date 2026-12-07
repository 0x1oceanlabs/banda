/**
 * OSC 52, write only (#1833, step 5): a program in the terminal, as nvim
 * or tmux over ssh, puts text on the clipboard with
 * `ESC ] 52 ; <where> ; <base64>` and BEL or ST. One that asks to read it
 * (`?`) is answered with nothing: no program reads the Person's
 * clipboard. Ghostty takes the sequence and puts it nowhere, so the Pane
 * finds it in what the terminal prints.
 */

const START = "\x1b]52;"
/** The longest sequence written, about 1 MB of text in base64; a longer
 * one is dropped whole, not cut. */
const LONGEST = 1_400_000
/** What ends a sequence's body, as Ghostty reads it: BEL, ESC (`ESC \` is
 * ST, any other ESC drops the sequence), CAN or SUB, which drop it too,
 * and the 8-bit ST. No base64 holds one. */
// eslint-disable-next-line no-control-regex -- control characters are what it finds
const STOPS = /[\x07\x18\x1a\x1b\x9c]/

/** Finds what a program puts on the clipboard in what it prints, a piece
 * at a time: a sequence cut between pieces is put together, and each
 * piece is read once. */
export class ClipboardWrites {
  /** The end of the last piece that may start a sequence. */
  private before = ""
  /** The body of a sequence begun and not ended, in pieces. */
  private body: string[] | null = null
  private size = 0
  /** Whether the body's last piece ended at an ESC, which ends it as
   * ST if `\` follows. */
  private escape = false

  /** The texts that `piece`, after the pieces before, puts on the
   * clipboard, in order. */
  read(piece: string): string[] {
    const texts: string[] = []
    let text = piece
    for (;;) {
      if (this.body) {
        if (this.escape) {
          this.escape = false
          if (text.startsWith("\\")) {
            this.end(texts, true)
            text = text.slice(1)
          } else {
            this.end(texts, false)
            // That ESC may start what comes next.
            this.before = "\x1b"
          }
          continue
        }
        const at = text.search(STOPS)
        if (at < 0 || (at === text.length - 1 && text[at] === "\x1b")) {
          this.add(at < 0 ? text : text.slice(0, at))
          this.escape = at >= 0
          return texts
        }
        this.add(text.slice(0, at))
        const stop = text[at]
        const st = stop === "\x1b" && text[at + 1] === "\\"
        this.end(texts, stop === "\x07" || stop === "\x9c" || st)
        // An ESC that is no ST may start what comes next.
        text = text.slice(st ? at + 2 : stop === "\x1b" ? at : at + 1)
        continue
      }
      const whole = this.before + text
      this.before = ""
      const at = whole.indexOf(START)
      if (at < 0) {
        this.before = startOf(whole)
        return texts
      }
      this.body = []
      this.size = 0
      text = whole.slice(at + START.length)
    }
  }

  /** Forgets a sequence begun: what comes next is another screen's. */
  over(): void {
    this.before = ""
    this.body = null
    this.escape = false
  }

  private add(text: string): void {
    this.size += text.length
    if (this.size <= LONGEST) this.body?.push(text)
  }

  private end(texts: string[], written: boolean): void {
    const body = this.body?.join("") ?? ""
    const fits = this.size <= LONGEST
    this.body = null
    const text = written && fits ? textOf(body) : null
    if (text) texts.push(text)
  }
}

/** The text that a sequence's `<where>;<base64>` puts on the clipboard;
 * none for a read (`?`), or for what is no base64 of UTF-8. */
function textOf(body: string): string | null {
  const semicolon = body.indexOf(";")
  const data = body.slice(semicolon + 1)
  if (semicolon < 0 || data === "?") return null
  try {
    const bytes = Uint8Array.from(atob(data), (letter) => letter.charCodeAt(0))
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes)
  } catch {
    return null
  }
}

/** The end of `text` that a sequence may start with. */
function startOf(text: string): string {
  for (let n = Math.min(START.length - 1, text.length); n > 0; n--) {
    if (START.startsWith(text.slice(-n))) return text.slice(-n)
  }
  return ""
}
