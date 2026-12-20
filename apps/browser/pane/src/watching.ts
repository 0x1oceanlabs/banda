/**
 * A machine's tab as a Pane watches it (ADR 0132, decision 6): the life
 * of its watch, how its picture fits the Pane, and its words. The stream
 * is `browser.watch` of the tab's machine; this holds one while the Pane
 * shows the tab and none otherwise, opens another once the Pane's size
 * rests, and acks each frame once it is drawn. It also says what waits
 * for the Person there, and whether the page's focus is where one types
 * (slice 3). Pure, with what it asks of the engine and the page handed
 * in, so plain tests cover it.
 */
import type { Refusal } from "@banda/contract"
import type {
  Chooser,
  Dialog,
  Driving,
  GivenFile,
  Handed,
  Point,
  PointerShape,
  Question,
  SeenTab,
  Watch,
  Watched,
  WatchEnd,
} from "@banda/contract/browser"

/** What a Pane is to the tab it watches: its page area in CSS pixels,
 * its screen's scale, and whether it is a phone's. */
export type Looks = Omit<Watch, "tab">

/** One frame of a watch. */
export type Frame = Extract<Watched, { kind: "frame" }>

/** A size in CSS pixels. */
export type Size = { width: number; height: number }

/** Where a picture is drawn in its box, and how many of the box's pixels
 * one of the page's is. */
export type Fit = Size & { left: number; top: number; scale: number }

/**
 * `page`, a frame's size in the page's CSS pixels, fitted whole into
 * `box` and centred: never stretched, so the box shows bars where its
 * shape is not the page's. The watcher whose Pane set the layout fills
 * its box; any other fits the picture it gets. None while either has no
 * size.
 */
export function fit(page: Size, box: Size): Fit | null {
  if (!(page.width > 0 && page.height > 0 && box.width > 0 && box.height > 0))
    return null
  const scale = Math.min(box.width / page.width, box.height / page.height)
  const width = page.width * scale
  const height = page.height * scale
  return {
    width,
    height,
    left: (box.width - width) / 2,
    top: (box.height - height) / 2,
    scale,
  }
}

/** Where `at`, a place in the page's CSS pixels, is in the box of `fit`. */
export function placed(at: Point, fit: Fit): Point {
  return { x: fit.left + at.x * fit.scale, y: fit.top + at.y * fit.scale }
}

/** How a watch stands: no frame yet, frames, or over, and why. */
export type Phase = "getting" | "live" | WatchEnd | "refused"

/** What a watch says of its tab besides its picture. */
export type Told = {
  phase: Phase
  url: string
  title: string
  /** Whether Back and Forward go anywhere: not known from a machine of
   * before #3479, and then the buttons stay lit. */
  back?: boolean | undefined
  forward?: boolean | undefined
  /** Why the page did not open, by Chromium's name of the error (#2023);
   * `url` is then the address asked for. */
  failed?: string | undefined
  /** The Agent whose call came to the tab last, and the turn its Task
   * ran then (`turn`), by when it began: the Pane shows it only while
   * that turn still runs (`drives`). */
  driver: (Driving & { turn?: number }) | null
  /** The site that Agent's Task asks the Person for, on this page. */
  asks: string | null
  /** The Question in that Task that asks for it, which the Pane
   * answers; none from a machine of before slice 3. */
  question?: Question | undefined
  /** The Agent the Person stopped in the tab. */
  stopped?: string | undefined
  /** The Agent that handed the tab to the Person, and for what. */
  handed?: Handed | undefined
  /** Whether the page's focus is where one types. */
  typing: boolean
  /** The pointer's shape the page asks for where the Person's pointer
   * is (#2023); none from a machine of before it. */
  pointer?: PointerShape | undefined
  /** The page's dialog, which the Person answers over the picture
   * (#3502); none from a machine of before it. */
  dialog?: Dialog | null | undefined
  /** The page's file chooser, which the Person gives files of the
   * machine over the picture (#3559). */
  chooser?: Chooser | null | undefined
  /** The files of the Person's device given the tab (#3678); none from a
   * machine of before it. */
  given?: readonly GivenFile[] | undefined
  /** Why the machine refused the watch, in its words. */
  refused?: string
}

/** Whether the page waits for the Person's answer over its picture: to
 * its dialog or its file chooser, which keep the focus they take. */
export const waits = (told: Told) => !!(told.dialog || told.chooser)

export const NOT_YET: Told = {
  phase: "getting",
  url: "",
  title: "",
  driver: null,
  asks: null,
  typing: false,
}

/** How long a Pane's size rests before the page is laid out for it: a
 * drag of its edge opens one watch, not one a pixel. */
export const RESTS = 250

type Opened = {
  looks: Looks
  stop: () => void
  /** Its id, as its frames name it; none before the first. */
  id?: number
  /** Whether it said where the page's focus is and the pointer's
   * shape: a new watch says so before its first frame only when one
   * types there or the pointer is not the arrow. */
  typing?: true
}

/** What a watch asks of the engine and the page. */
export type Around = {
  /** Opens `browser.watch` for a Pane that looks so; returns how to drop
   * it. `ended` hears the machine end or refuse it. */
  open: (
    looks: Looks,
    hear: (said: Watched) => void,
    ended: (refusal?: Refusal) => void
  ) => () => void
  /** Says the frame was drawn: `browser.watched`. */
  ack: (watch: number, frame: number) => void
  /** Draws a frame; done once it shows. */
  draw: (frame: Frame) => Promise<void>
  /** The Person copied or cut `text` in the page: for the device's
   * clipboard. */
  copied: (text: string) => void
  /** Hears what the watch says of its tab, each time it changes. */
  tell: (told: Told) => void
  /** The turn the Task of `agent` runs now, by when it began; none
   * while it runs none. */
  turnOf: (agent: string) => number | undefined
  /** Runs `run` in `ms`; returns how to take it back. */
  later: (run: () => void, ms: number) => () => void
}

const same = (a: Looks, b: Looks) =>
  a.width === b.width &&
  a.height === b.height &&
  a.scale === b.scale &&
  a.phone === b.phone

/**
 * The watch of one tab by one Pane.
 *
 * - `shown(looks)`: the Pane shows the tab, and looks so. The first time,
 *   and after `hidden`, it opens a watch at once. A new size opens
 *   another once it rested `RESTS` ms, and drops the old one then: the
 *   page is laid out for the watch that began last.
 * - `hidden()`: nobody sees the tab here. The watch is dropped, so
 *   nothing streams; what it told stays, and the Pane keeps its last
 *   picture.
 * - A frame is drawn, then acked, which lets the next come. One of a
 *   watch dropped meanwhile is neither.
 * - `ended`, or a refusal, is the end: a tab that closed is not asked
 *   for again.
 */
export class Watching {
  #around: Around
  #told: Told = NOT_YET
  #open: Opened | null = null
  #resting: (() => void) | null = null
  #over = false

  constructor(around: Around) {
    this.#around = around
  }

  get told(): Told {
    return this.#told
  }

  /** The watch that streams now, by its id, which the Person's acts
   * name; none before its first frame, and while none streams. */
  get watch(): number | undefined {
    return this.#open?.id
  }

  shown(looks: Looks): void {
    if (this.#over) return
    this.#resting?.()
    this.#resting = null
    if (!this.#open) return this.#begin(looks)
    if (same(this.#open.looks, looks)) return
    this.#resting = this.#around.later(() => {
      this.#resting = null
      this.#begin(looks)
    }, RESTS)
  }

  hidden(): void {
    this.#resting?.()
    this.#resting = null
    this.#open?.stop()
    this.#open = null
  }

  #say(change: Partial<Told>): void {
    this.#told = { ...this.#told, ...change }
    this.#around.tell(this.#told)
  }

  #end(phase: Phase, refused?: string): void {
    this.#over = true
    this.hidden()
    this.#say({
      phase,
      driver: null,
      asks: null,
      question: undefined,
      stopped: undefined,
      handed: undefined,
      given: undefined,
      typing: false,
      pointer: undefined,
      refused,
    })
  }

  /** Opens a watch for `looks`, then drops the one before it: the
   * screencast never stops between them. */
  #begin(looks: Looks): void {
    const before = this.#open
    const opened: Opened = { looks, stop: () => {} }
    this.#open = opened
    const mine = () => this.#open === opened
    opened.stop = this.#around.open(
      looks,
      (said) => {
        if (mine()) this.#hear(said, opened)
      },
      (refusal) => {
        if (!mine()) return
        // A tab the machine has no more is a tab that closed.
        if (refusal?.code === "not_found") this.#end("closed")
        else this.#end("refused", refusal?.message)
      }
    )
    before?.stop()
  }

  #hear(said: Watched, opened: Opened): void {
    const mine = () => this.#open === opened
    switch (said.kind) {
      case "page": {
        const { url, title, back, forward, failed } = said
        return this.#say({ url, title, back, forward, failed })
      }
      case "state": {
        const driver = said.driver && {
          ...said.driver,
          turn: this.#around.turnOf(said.driver.agent),
        }
        // A dialog or a chooser names the watch, which a page a dialog
        // stops may picture no frame of: the Person answers it under
        // that watch.
        if (said.watch) opened.id ??= said.watch
        return this.#say({
          driver,
          asks: said.asks,
          question: said.question,
          stopped: said.stopped,
          handed: said.handed,
          dialog: said.dialog ?? null,
          chooser: said.chooser ?? null,
          given: said.given,
        })
      }
      case "typing":
        opened.typing = true
        // The pointer's shape is said only as it changes.
        return this.#say(
          said.pointer
            ? { typing: said.on, pointer: said.pointer }
            : { typing: said.on }
        )
      case "copied":
        return this.#around.copied(said.text)
      case "ended":
        return this.#end(said.why)
      case "frame":
        opened.id = said.watch
        // A watch that said nothing of it before its first frame has a
        // page nobody types in, and the arrow over it.
        if (!opened.typing) {
          opened.typing = true
          if (this.#told.typing || this.#told.pointer)
            this.#say({ typing: false, pointer: undefined })
        }
        void this.#around
          .draw(said)
          // A picture that would not draw is not shown, and the next
          // still comes.
          .catch(() => {})
          .then(() => {
            if (!mine()) return
            this.#around.ack(said.watch, said.frame)
            if (this.#told.phase === "getting") this.#say({ phase: "live" })
          })
    }
  }
}

/**
 * Whether the Agent a watch names drives its tab now, as the pill and the
 * cursor say it: only while the turn its Task ran at its last step still
 * runs (`now`, by when it began). The machine goes on naming it after the
 * turn ended, as it hears of no turn.
 */
export function drives(driver: Told["driver"], now: number | undefined) {
  return driver !== null && driver.turn !== undefined && driver.turn === now
}

/**
 * Whether the machine's list of tabs, `listed`, says the Agent `agent`
 * left the tab `tab` for another (`here`, #4257): driven by none then, as
 * its Pane and the Task's docked tab both say (#4268). A list that says nothing
 * of it, as an older machine's or none yet, leaves it to the watch.
 */
export function leftFor(
  listed: readonly SeenTab[],
  tab: number,
  agent: string | undefined
): boolean {
  const seen = listed.find((each) => each.id === tab)
  return seen?.here === false && seen.driving?.agent === agent
}

/**
 * Whether what the Person does over the picture reaches the page: only
 * over a live watch's own frame, `drawn`. A picture kept from before, as a
 * tab shown again draws while its watch gets its first frame (#4696),
 * takes no click or key: they reach nothing, as over the getting words
 * before. Nor does a page that failed, or a machine away.
 */
export const takesActs = (told: Told, away: boolean, drawn: boolean) =>
  told.phase === "live" && !told.failed && !away && drawn

/** What the empty place says before the first frame. */
export const gettingWords = (machine: string) =>
  `Getting the page from ${machine}`

/** What the empty place says of a watch that is over. */
export function overWords(told: Told, machine: string): string | undefined {
  switch (told.phase) {
    case "closed":
      return `This tab was closed on ${machine}.`
    case "stopped":
      return `The browser on ${machine} stopped, and this tab closed with it.`
    case "refused":
      return told.refused ?? `${machine} does not show this tab.`
    default:
      return undefined
  }
}

/** The machine's tab `browser_open` answered with, by its id; none in
 * any other answer. The words are the engine part's own (`open` in
 * `apps/browser/engine/src/lib.rs`), which a test holds this to. */
export function openedTab(answer: string): number | undefined {
  const found = /^Opened tab (\d+)\./.exec(answer)
  return found ? Number(found[1]) : undefined
}
